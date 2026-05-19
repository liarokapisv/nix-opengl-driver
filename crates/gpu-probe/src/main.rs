//! gpu-probe — enumerate GPU userspace via each loader chain.

mod egl;
mod opencl;
mod opengl;
mod opengl_triangle;
mod probe_result;
mod vulkan;

use clap::{Parser, Subcommand};
use probe_result::ProbeResult;

#[derive(Parser)]
#[command(
    name = "gpu-probe",
    about = "Probe GPU loader chains via /run/opengl-driver"
)]
struct Cli {
    #[command(subcommand)]
    api: Api,
}

#[derive(Subcommand)]
enum Api {
    /// Enumerate Vulkan physical devices via libvulkan.
    Vulkan,
    /// Query EGL display vendor/version via libEGL.
    Egl,
    /// Create a headless OpenGL context and report renderer.
    Opengl,
    /// Enumerate OpenCL platforms and devices via libOpenCL.
    Opencl,
    /// OpenGL workload: render a solid-color triangle to an
    /// offscreen FBO and verify the center pixel byte values.
    OpenglTriangle,
}

fn main() {
    let cli = Cli::parse();

    // Mesa 25.x's NIR/LIR shader dumps go to FD 1 (stdout) regardless
    // of NIR_PRINT / MESA_DEBUG env vars in this build. They'd
    // contaminate the JSON line consumers parse from our stdout.
    //
    // Strategy: save the real stdout to FD 100, replace FD 1 with
    // /dev/null for the duration of the probe (Mesa's chatty writes
    // get dropped), then restore the real stdout via FD 100 before
    // we emit our JSON. Keeps stderr untouched so genuine error
    // messages still surface for humans.
    let saved_stdout = unsafe { libc::dup(1) };
    if saved_stdout >= 0 {
        let devnull = unsafe { libc::open(c"/dev/null".as_ptr(), libc::O_WRONLY) };
        if devnull >= 0 {
            unsafe { libc::dup2(devnull, 1) };
            unsafe { libc::close(devnull) };
        }
    }

    let result: ProbeResult = match cli.api {
        Api::Vulkan => vulkan::probe(),
        Api::Egl => egl::probe(),
        Api::Opengl => opengl::probe(),
        Api::Opencl => opencl::probe(),
        Api::OpenglTriangle => opengl_triangle::probe(),
    };

    // Restore real stdout.
    if saved_stdout >= 0 {
        unsafe { libc::dup2(saved_stdout, 1) };
        unsafe { libc::close(saved_stdout) };
    }

    let json = serde_json::to_string(&result)
        .unwrap_or_else(|_| String::from("{\"error\":\"serialize\"}"));
    println!("{json}");
    if matches!(result.status, probe_result::ProbeStatus::Failed) {
        std::process::exit(1);
    }
}
