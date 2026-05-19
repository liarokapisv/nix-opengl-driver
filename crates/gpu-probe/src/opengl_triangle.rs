//! OpenGL workload: render a solid-color triangle to an offscreen
//! framebuffer, read back the pixel data, and verify the center pixel
//! holds the expected color.
//!
//! Goes beyond enumeration (the `opengl` probe): exercises shader
//! compile/link, VBO/VAO setup, FBO + color attachment, draw, and
//! `glReadPixels` — i.e. most of the GL state machine a real
//! application uses. llvmpipe / lavapipe / RADV-software produce
//! bit-exact deterministic pixels for this workload, so we can
//! assert byte values directly.

use crate::probe_result::{DeviceInfo, ProbeResult, WorkloadOutcome};
use khronos_egl as egl;
use std::ffi::{c_void, CStr};

const PLATFORM_SURFACELESS_MESA: egl::Enum = 0x31DD;

const FB_W: i32 = 64;
const FB_H: i32 = 64;

/// Trivial passthrough vertex shader.
const VERT_SRC: &str = r#"#version 330 core
layout(location = 0) in vec2 a_pos;
void main() { gl_Position = vec4(a_pos, 0.0, 1.0); }
"#;

/// Fragment shader writes a single solid color we'll verify against.
const FRAG_SRC: &str = r#"#version 330 core
out vec4 frag;
void main() { frag = vec4(1.0, 0.0, 0.0, 1.0); }
"#;

pub fn probe() -> ProbeResult {
    let api = "opengl-triangle";

    let lib = match unsafe { libloading::Library::new("libEGL.so.1") } {
        Ok(l) => l,
        Err(e) => return ProbeResult::failed(api, format!("dlopen libEGL.so.1 failed: {e}")),
    };
    let egl = match unsafe { egl::DynamicInstance::<egl::EGL1_5>::load_required_from(lib) } {
        Ok(e) => e,
        Err(e) => return ProbeResult::failed(api, format!("load EGL 1.5 failed: {e}")),
    };

    let display = match unsafe {
        egl.get_platform_display(
            PLATFORM_SURFACELESS_MESA,
            egl::DEFAULT_DISPLAY,
            &[egl::ATTRIB_NONE],
        )
    } {
        Ok(d) => d,
        Err(e) => return ProbeResult::failed(api, format!("eglGetPlatformDisplay failed: {e}")),
    };
    if let Err(e) = egl.initialize(display) {
        return ProbeResult::failed(api, format!("eglInitialize failed: {e}"));
    }
    if let Err(e) = egl.bind_api(egl::OPENGL_API) {
        return ProbeResult::failed(api, format!("eglBindAPI(OPENGL_API) failed: {e}"));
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
        Ok(None) => return ProbeResult::failed(api, "no EGL config matched"),
        Err(e) => return ProbeResult::failed(api, format!("eglChooseConfig failed: {e}")),
    };

    // GL 3.3 Core context.
    let ctx_attribs = [
        egl::CONTEXT_MAJOR_VERSION,
        3,
        egl::CONTEXT_MINOR_VERSION,
        3,
        0x30FD, /* EGL_CONTEXT_OPENGL_PROFILE_MASK */
        0x00000001, /* CORE_PROFILE_BIT */
        egl::NONE,
    ];
    let context = match egl.create_context(display, config, None, &ctx_attribs) {
        Ok(c) => c,
        Err(e) => return ProbeResult::failed(api, format!("eglCreateContext failed: {e}")),
    };
    if let Err(e) = egl.make_current(display, None, None, Some(context)) {
        return ProbeResult::failed(api, format!("eglMakeCurrent failed: {e}"));
    }

    gl::load_with(|s| match egl.get_proc_address(s) {
        Some(addr) => addr as *const c_void,
        None => std::ptr::null(),
    });

    let renderer = unsafe { gl_get_string(gl::RENDERER) };
    let vendor = unsafe { gl_get_string(gl::VENDOR) };
    let version = unsafe { gl_get_string(gl::VERSION) };

    let workload_outcome = unsafe { render_and_verify(api) };

    // Tear down regardless of workload outcome.
    let _ = egl.make_current(display, None, None, None);
    let _ = egl.destroy_context(display, context);
    let _ = egl.terminate(display);

    let devices = vec![DeviceInfo {
        name: renderer,
        vendor,
        driver: Some(version),
    }];

    match workload_outcome {
        Ok(w) => ProbeResult::ok_with_workload(api, devices, w),
        Err(e) => ProbeResult::failed(api, e),
    }
}

/// All GL calls live in here. Returns `Ok(WorkloadOutcome)` on success
/// (workload ran AND pixel verification passed) or `Err(reason)` on
/// any failure.
unsafe fn render_and_verify(_api: &str) -> Result<WorkloadOutcome, String> {
    // ----- FBO + color attachment -----
    let mut fbo: u32 = 0;
    gl::GenFramebuffers(1, &mut fbo);
    gl::BindFramebuffer(gl::FRAMEBUFFER, fbo);

    let mut tex: u32 = 0;
    gl::GenTextures(1, &mut tex);
    gl::BindTexture(gl::TEXTURE_2D, tex);
    gl::TexImage2D(
        gl::TEXTURE_2D, 0,
        gl::RGBA8 as i32,
        FB_W, FB_H,
        0,
        gl::RGBA, gl::UNSIGNED_BYTE,
        std::ptr::null(),
    );
    gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::NEAREST as i32);
    gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::NEAREST as i32);

    gl::FramebufferTexture2D(
        gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0,
        gl::TEXTURE_2D, tex, 0,
    );
    let fb_status = gl::CheckFramebufferStatus(gl::FRAMEBUFFER);
    if fb_status != gl::FRAMEBUFFER_COMPLETE {
        return Err(format!("FBO incomplete: 0x{fb_status:x}"));
    }

    gl::Viewport(0, 0, FB_W, FB_H);
    gl::ClearColor(0.0, 0.0, 0.0, 1.0);
    gl::Clear(gl::COLOR_BUFFER_BIT);

    // ----- Shader program -----
    let vs = compile_shader(gl::VERTEX_SHADER, VERT_SRC)?;
    let fs = compile_shader(gl::FRAGMENT_SHADER, FRAG_SRC)?;
    let prog = gl::CreateProgram();
    gl::AttachShader(prog, vs);
    gl::AttachShader(prog, fs);
    gl::LinkProgram(prog);
    let mut linked: i32 = 0;
    gl::GetProgramiv(prog, gl::LINK_STATUS, &mut linked);
    if linked == 0 {
        return Err(format!("program link failed: {}", program_info_log(prog)));
    }
    gl::DeleteShader(vs);
    gl::DeleteShader(fs);

    // ----- VBO + VAO -----
    let verts: [f32; 6] = [-0.9, -0.9, 0.9, -0.9, 0.0, 0.9];
    let mut vao: u32 = 0;
    let mut vbo: u32 = 0;
    gl::GenVertexArrays(1, &mut vao);
    gl::BindVertexArray(vao);
    gl::GenBuffers(1, &mut vbo);
    gl::BindBuffer(gl::ARRAY_BUFFER, vbo);
    gl::BufferData(
        gl::ARRAY_BUFFER,
        std::mem::size_of_val(&verts) as isize,
        verts.as_ptr() as *const _,
        gl::STATIC_DRAW,
    );
    gl::VertexAttribPointer(0, 2, gl::FLOAT, gl::FALSE, 0, std::ptr::null());
    gl::EnableVertexAttribArray(0);

    // ----- Draw -----
    gl::UseProgram(prog);
    gl::DrawArrays(gl::TRIANGLES, 0, 3);
    gl::Finish();

    let err = gl::GetError();
    if err != gl::NO_ERROR {
        return Err(format!("GL error after draw: 0x{err:x}"));
    }

    // ----- Read pixels -----
    let mut pixels = vec![0u8; (FB_W * FB_H * 4) as usize];
    gl::ReadPixels(
        0, 0, FB_W, FB_H,
        gl::RGBA, gl::UNSIGNED_BYTE,
        pixels.as_mut_ptr() as *mut _,
    );

    // ----- Verify -----
    // Center pixel of an FB_W×FB_H framebuffer with the triangle
    // covering most of the viewport should be solid red.
    let cx = FB_W as usize / 2;
    let cy = FB_H as usize / 2;
    let idx = (cy * FB_W as usize + cx) * 4;
    let r = pixels[idx];
    let g = pixels[idx + 1];
    let b = pixels[idx + 2];
    let a = pixels[idx + 3];
    if (r, g, b, a) != (255, 0, 0, 255) {
        return Err(format!(
            "center pixel ({cx}, {cy}) = ({r}, {g}, {b}, {a}); expected (255, 0, 0, 255)"
        ));
    }

    // Cleanup.
    gl::DeleteBuffers(1, &vbo);
    gl::DeleteVertexArrays(1, &vao);
    gl::DeleteProgram(prog);
    gl::DeleteTextures(1, &tex);
    gl::DeleteFramebuffers(1, &fbo);

    Ok(WorkloadOutcome {
        name: "triangle".to_string(),
        check: format!(
            "center pixel ({FB_W}x{FB_H}/2) == (255, 0, 0, 255)"
        ),
    })
}

unsafe fn compile_shader(kind: u32, src: &str) -> Result<u32, String> {
    let sh = gl::CreateShader(kind);
    let src_c = std::ffi::CString::new(src).map_err(|e| e.to_string())?;
    let ptr = src_c.as_ptr();
    gl::ShaderSource(sh, 1, &ptr, std::ptr::null());
    gl::CompileShader(sh);
    let mut compiled: i32 = 0;
    gl::GetShaderiv(sh, gl::COMPILE_STATUS, &mut compiled);
    if compiled == 0 {
        return Err(format!("shader compile failed: {}", shader_info_log(sh)));
    }
    Ok(sh)
}

unsafe fn shader_info_log(sh: u32) -> String {
    let mut len: i32 = 0;
    gl::GetShaderiv(sh, gl::INFO_LOG_LENGTH, &mut len);
    if len <= 0 {
        return "<no info log>".to_string();
    }
    let mut buf = vec![0u8; len as usize];
    gl::GetShaderInfoLog(sh, len, std::ptr::null_mut(), buf.as_mut_ptr() as *mut _);
    String::from_utf8_lossy(&buf[..buf.len().saturating_sub(1)]).into_owned()
}

unsafe fn program_info_log(prog: u32) -> String {
    let mut len: i32 = 0;
    gl::GetProgramiv(prog, gl::INFO_LOG_LENGTH, &mut len);
    if len <= 0 {
        return "<no info log>".to_string();
    }
    let mut buf = vec![0u8; len as usize];
    gl::GetProgramInfoLog(prog, len, std::ptr::null_mut(), buf.as_mut_ptr() as *mut _);
    String::from_utf8_lossy(&buf[..buf.len().saturating_sub(1)]).into_owned()
}

unsafe fn gl_get_string(name: u32) -> String {
    let ptr = gl::GetString(name);
    if ptr.is_null() {
        return String::new();
    }
    CStr::from_ptr(ptr as *const _).to_string_lossy().into_owned()
}
