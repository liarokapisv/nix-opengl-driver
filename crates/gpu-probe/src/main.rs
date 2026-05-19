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

    // Mesa scatters chatty output across BOTH stdout (NIR/LIR shader
    // dumps on 25.x) AND stderr (e.g. `amdgpu: os_same_file_description
    // couldn't determine...` on hardware paths) regardless of
    // NIR_PRINT / MESA_DEBUG env vars. The probe's caller (`run.sh`,
    // CI) redirects with `> $out 2>&1`, conflating both streams; non-
    // JSON noise on either stream would break `jq` parsing.
    //
    // Strategy: save fd 1 and fd 2 to high FDs, replace both with
    // /dev/null for the probe's duration, restore from the saves
    // before emitting JSON on stdout. Any error path we control writes
    // to the `error` field of the ProbeResult JSON, not to stderr —
    // so suppressing stderr during the probe loses no signal.
    let saved_stdout = unsafe { libc::dup(1) };
    let saved_stderr = unsafe { libc::dup(2) };
    if saved_stdout >= 0 && saved_stderr >= 0 {
        let devnull = unsafe { libc::open(c"/dev/null".as_ptr(), libc::O_WRONLY) };
        if devnull >= 0 {
            unsafe { libc::dup2(devnull, 1) };
            unsafe { libc::dup2(devnull, 2) };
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

    // Restore both fds.
    if saved_stdout >= 0 {
        unsafe { libc::dup2(saved_stdout, 1) };
        unsafe { libc::close(saved_stdout) };
    }
    if saved_stderr >= 0 {
        unsafe { libc::dup2(saved_stderr, 2) };
        unsafe { libc::close(saved_stderr) };
    }

    let json = serde_json::to_string(&result)
        .unwrap_or_else(|_| String::from("{\"error\":\"serialize\"}"));
    println!("{json}");
    if matches!(result.status, probe_result::ProbeStatus::Failed) {
        std::process::exit(1);
    }
}
