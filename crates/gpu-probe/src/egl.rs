//! EGL probe: dlopen libEGL, init surfaceless display, query EGL_VENDOR / EGL_VERSION.
//!
//! Use the EGL 1.5 platform API with EGL_PLATFORM_SURFACELESS_MESA so the
//! probe works inside containers that have no DRM device / X server / Wayland
//! socket. Falls back to default display if EGL 1.5 isn't available.

use crate::probe_result::{DeviceInfo, ProbeResult};
use khronos_egl as egl;

// EGL_PLATFORM_SURFACELESS_MESA — Mesa-specific platform that initializes a
// display backed by nothing but the loader, no DRM fd needed. Defined in the
// EGL_MESA_platform_surfaceless extension and present in modern Mesa.
const PLATFORM_SURFACELESS_MESA: egl::Enum = 0x31DD;

pub fn probe() -> ProbeResult {
    let lib = match unsafe { libloading::Library::new("libEGL.so.1") } {
        Ok(l) => l,
        Err(e) => return ProbeResult::failed("egl", format!("dlopen libEGL.so.1 failed: {e}")),
    };
    let egl = match unsafe { egl::DynamicInstance::<egl::EGL1_5>::load_required_from(lib) } {
        Ok(e) => e,
        Err(e) => return ProbeResult::failed("egl", format!("load EGL 1.5 symbols failed: {e}")),
    };

    let display = match unsafe {
        egl.get_platform_display(
            PLATFORM_SURFACELESS_MESA,
            egl::DEFAULT_DISPLAY,
            &[egl::ATTRIB_NONE],
        )
    } {
        Ok(d) => d,
        Err(e) => {
            return ProbeResult::failed(
                "egl",
                format!("eglGetPlatformDisplay(SURFACELESS_MESA) failed: {e}"),
            )
        }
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
                name: format!("EGL surfaceless ({version})"),
                vendor,
                driver: Some(version),
            }],
        )
    }
}
