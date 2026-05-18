//! EGL probe: dlopen libEGL, init default display, query EGL_VENDOR / EGL_VERSION.
//!
//! Dynamic-loading flavor so the binary's RUNPATH (pointing into the farm)
//! decides which libEGL.so.1 is resolved at runtime.

use crate::probe_result::{DeviceInfo, ProbeResult};
use khronos_egl as egl;

pub fn probe() -> ProbeResult {
    let lib = match unsafe { libloading::Library::new("libEGL.so.1") } {
        Ok(l) => l,
        Err(e) => return ProbeResult::failed("egl", format!("dlopen libEGL.so.1 failed: {e}")),
    };
    let egl = match unsafe { egl::DynamicInstance::<egl::EGL1_4>::load_required_from(lib) } {
        Ok(e) => e,
        Err(e) => return ProbeResult::failed("egl", format!("load EGL 1.4 symbols failed: {e}")),
    };

    let display = match unsafe { egl.get_display(egl::DEFAULT_DISPLAY) } {
        Some(d) => d,
        None => return ProbeResult::failed("egl", "eglGetDisplay returned NO_DISPLAY"),
    };

    if let Err(e) = egl.initialize(display) {
        return ProbeResult::failed("egl", format!("eglInitialize failed: {e}"));
    }

    let vendor = egl
        .query_string(Some(display), egl::VENDOR)
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let version = egl
        .query_string(Some(display), egl::VERSION)
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();

    let _ = egl.terminate(display);

    if vendor.is_empty() && version.is_empty() {
        ProbeResult::failed("egl", "no vendor/version strings returned")
    } else {
        ProbeResult::ok(
            "egl",
            vec![DeviceInfo {
                name: format!("EGL default display ({version})"),
                vendor,
                driver: Some(version),
            }],
        )
    }
}
