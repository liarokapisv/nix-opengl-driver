//! gpu-probe — enumerate GPU userspace via each loader chain.

mod egl;
mod opencl;
mod opengl;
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
}

fn main() {
    let cli = Cli::parse();
    let result: ProbeResult = match cli.api {
        Api::Vulkan => vulkan::probe(),
        Api::Egl => egl::probe(),
        Api::Opengl => opengl::probe(),
        Api::Opencl => opencl::probe(),
    };
    let json = serde_json::to_string(&result)
        .unwrap_or_else(|_| String::from("{\"error\":\"serialize\"}"));
    println!("{json}");
    if matches!(result.status, probe_result::ProbeStatus::Failed) {
        std::process::exit(1);
    }
}
