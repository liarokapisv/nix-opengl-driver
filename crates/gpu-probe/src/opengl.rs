//! OpenGL probe: surfaceless EGL context + glGetString(RENDERER/VENDOR/VERSION).
//!
//! Verifies that libglvnd in the farm dispatches to the right GL ICD
//! (Mesa llvmpipe in the CPU-only case).

use crate::probe_result::{DeviceInfo, ProbeResult};
use khronos_egl as egl;
use std::ffi::{c_void, CStr};

const PLATFORM_SURFACELESS_MESA: egl::Enum = 0x31DD;

pub fn probe() -> ProbeResult {
    let lib = match unsafe { libloading::Library::new("libEGL.so.1") } {
        Ok(l) => l,
        Err(e) => return ProbeResult::failed("opengl", format!("dlopen libEGL.so.1 failed: {e}")),
    };
    let egl = match unsafe { egl::DynamicInstance::<egl::EGL1_5>::load_required_from(lib) } {
        Ok(e) => e,
        Err(e) => return ProbeResult::failed("opengl", format!("load EGL 1.5 failed: {e}")),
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
                "opengl",
                format!("eglGetPlatformDisplay(SURFACELESS_MESA) failed: {e}"),
            )
        }
    };
    if let Err(e) = egl.initialize(display) {
        return ProbeResult::failed("opengl", format!("eglInitialize failed: {e}"));
    }

    if let Err(e) = egl.bind_api(egl::OPENGL_API) {
        return ProbeResult::failed("opengl", format!("eglBindAPI(OPENGL_API) failed: {e}"));
    }

    let config_attribs = [
        egl::SURFACE_TYPE,
        egl::PBUFFER_BIT,
        egl::RENDERABLE_TYPE,
        egl::OPENGL_BIT,
        egl::NONE,
    ];
    let config = match egl.choose_first_config(display, &config_attribs) {
        Ok(Some(c)) => c,
        Ok(None) => return ProbeResult::failed("opengl", "no EGL config matched"),
        Err(e) => return ProbeResult::failed("opengl", format!("eglChooseConfig failed: {e}")),
    };

    let ctx_attribs = [egl::CONTEXT_MAJOR_VERSION, 3, egl::NONE];
    let context = match egl.create_context(display, config, None, &ctx_attribs) {
        Ok(c) => c,
        Err(e) => return ProbeResult::failed("opengl", format!("eglCreateContext failed: {e}")),
    };

    if let Err(e) = egl.make_current(display, None, None, Some(context)) {
        return ProbeResult::failed(
            "opengl",
            format!("eglMakeCurrent(surfaceless) failed: {e}"),
        );
    }

    gl::load_with(|s| match egl.get_proc_address(s) {
        Some(addr) => addr as *const c_void,
        None => std::ptr::null(),
    });

    let renderer = unsafe { gl_get_string(gl::RENDERER) };
    let vendor = unsafe { gl_get_string(gl::VENDOR) };
    let version = unsafe { gl_get_string(gl::VERSION) };

    let _ = egl.make_current(display, None, None, None);
    let _ = egl.destroy_context(display, context);
    let _ = egl.terminate(display);

    if renderer.is_empty() {
        ProbeResult::failed("opengl", "glGetString(GL_RENDERER) returned empty")
    } else {
        ProbeResult::ok(
            "opengl",
            vec![DeviceInfo {
                name: renderer,
                vendor,
                driver: Some(version),
            }],
        )
    }
}

unsafe fn gl_get_string(name: u32) -> String {
    let ptr = gl::GetString(name);
    if ptr.is_null() {
        return String::new();
    }
    CStr::from_ptr(ptr as *const _)
        .to_string_lossy()
        .into_owned()
}
