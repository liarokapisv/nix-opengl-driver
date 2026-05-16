# 01 — Dispatch layer (Tier 2)

The dispatch layer is the set of loaders that expose a stable public
API to applications and forward calls to whichever vendor
implementation is installed. Six components live here, all
unconditionally pulled from nixpkgs (see
[`00-overview.md`](00-overview.md) §"The libc-ABI invariant").

## libglvnd

YAML stub: [`components/libglvnd.yaml`](components/libglvnd.yaml).

`libglvnd` is the OpenGL Vendor-Neutral Dispatch library. It owns
the SONAMEs `libGL.so.1`, `libGLX.so.0`, `libEGL.so.1`,
`libOpenGL.so.0`, `libGLESv1_CM.so.1`, and `libGLESv2.so.2`. When an
application calls e.g. `glXMakeCurrent`, glvnd's dispatcher resolves
the active vendor — for GLX, by inspecting the X display's vendor
string; for EGL, by reading vendor JSON manifests at
`share/glvnd/egl_vendor.d/*.json`. Each manifest looks like:

```json
{
  "file_format_version" : "1.0.0",
  "ICD" : {
    "library_path" : "libEGL_nvidia.so.0"
  }
}
```

(Real example: `share/glvnd/egl_vendor.d/10_nvidia.json` from the
NVIDIA driver package.) glvnd then `dlopen`s the named provider —
`libEGL_nvidia.so.0`, `libEGL_mesa.so.0`, etc. — and forwards the
call. The provider library is the *real* EGL implementation; glvnd
is just a dispatcher.

Override env vars (applications and debug tools set these; the
recipe never does):
- `__EGL_VENDOR_LIBRARY_FILENAMES` — colon-separated list of
  specific manifest files to use.
- `__EGL_VENDOR_LIBRARY_DIRS` — colon-separated list of directories
  to scan instead of the default.
- `__GLX_VENDOR_LIBRARY_NAME` — force a specific GLX vendor
  (`nvidia`, `mesa`); useful for `prime` offload.

History: see [`09-deprecated.md`](09-deprecated.md) §"Pre-glvnd
`libGL.so`" for the alternatives-style mess this replaced.

## vulkan-loader

YAML stub: [`components/vulkan-loader.yaml`](components/vulkan-loader.yaml).

The Khronos Vulkan loader. Owns `libvulkan.so.1`. Independent of
glvnd — Vulkan was designed after the dispatch wars and bakes
loader-driver separation into its spec. The loader discovers ICDs
via JSON manifests under `share/vulkan/icd.d/*.json`:

```json
{
  "file_format_version": "1.0.0",
  "ICD": {
    "library_path": "libvulkan_radeon.so",
    "api_version": "1.3.255"
  }
}
```

Layers (validation, overlay, capture, …) follow a parallel
mechanism under `share/vulkan/implicit_layer.d/*.json` (auto-loaded
subject to env opt-out) and `share/vulkan/explicit_layer.d/*.json`
(must be opted in via `VK_INSTANCE_LAYERS` or `VK_LOADER_LAYERS_ENABLE`).

Override env vars:
- `VK_ICD_FILENAMES` — explicit list of ICD manifest files (overrides
  filesystem scan entirely).
- `VK_DRIVER_FILES` — newer alias for `VK_ICD_FILENAMES` (loader
  ≥1.3.207).
- `VK_LAYER_PATH` — directories to scan for layer manifests.
- `VK_INSTANCE_LAYERS` — colon-separated list of explicit layers to
  enable.
- `VK_LOADER_LAYERS_DISABLE` — disable implicit layers (e.g. when
  Steam disables `MangoHud` per-game).

Authoritative docs: Khronos
[`LoaderApplicationInterface.md`](https://github.com/KhronosGroup/Vulkan-Loader/blob/main/docs/LoaderApplicationInterface.md)
and
[`LoaderDriverInterface.md`](https://github.com/KhronosGroup/Vulkan-Loader/blob/main/docs/LoaderDriverInterface.md).

## ocl-icd

YAML stub: [`components/ocl-icd.yaml`](components/ocl-icd.yaml).

The OpenCL ICD loader, owning `libOpenCL.so.1`. Separate from
`vulkan-loader` (different working group, different era) and from
glvnd. Discovery uses `/etc/OpenCL/vendors/*.icd` — each file contains
**one line** giving the absolute path to a vendor ICD `.so`. Example:

```
/run/opengl-driver/lib/libnvidia-opencl.so.1
```

That's it. No JSON, no versioning fields. The loader iterates the
files, `dlopen`s each path, and probes for the
`clIcdGetPlatformIDsKHR` entry point.

Override env var:
- `OCL_ICD_VENDORS` — alternative directory or single file to use
  instead of `/etc/OpenCL/vendors/`.

Note that `/etc/OpenCL/vendors/` is **not** inside the
`/run/opengl-driver` tree — it lives at the system root. NixOS works
around this with a tmpfiles rule + symlink; non-NixOS environments
need the equivalent, which is one of the open questions for the
recipe (track this as a future-work item in the recipe, not here).

## libdrm

YAML stub: [`components/libdrm.yaml`](components/libdrm.yaml).

The Direct Rendering Manager userspace. Owns `libdrm.so.2` plus the
per-vendor sub-libraries that vendor ICDs link directly:
- `libdrm_amdgpu.so.1` — AMD GPU GEM/PRIME helpers.
- `libdrm_intel.so.1` — Intel GEM helpers.
- `libdrm_radeon.so.1` — old AMD pre-amdgpu helpers.
- `libdrm_nouveau.so.2` — Nouveau helpers.

`libdrm` is propagated automatically by `pkgs.mesa` (so it ends up in
the farm by virtue of Mesa being there), but it has its own YAML stub
because Vulkan ICDs link to it directly and Tier-2 status matters for
the libc-ABI invariant: `libdrm` is one of the very few non-libc
transitive deps that may *also* be bind-mounted along with NVIDIA's
host userspace (see [`03-nvidia.md`](03-nvidia.md) §"Source strategy
2").

## libva

YAML stub: [`components/libva.yaml`](components/libva.yaml).

The Video Acceleration API loader. Owns `libva.so.2` (current ABI;
also ships `libva-drm.so.2`, `libva-x11.so.2`, `libva-wayland.so.2`
for the per-windowing-system entry points). At runtime, libva
constructs a driver filename from `LIBVA_DRIVER_NAME` (or auto-detects
from the DRM device) and `dlopen`s
`${LIBVA_DRIVERS_PATH}/${driver}_drv_video.so`. Default
`LIBVA_DRIVERS_PATH` includes `/run/opengl-driver/lib/dri/`.

Per-vendor drivers are documented in
[`04-video.md`](04-video.md) §"VAAPI drivers".

Override env vars:
- `LIBVA_DRIVERS_PATH` — directory containing `${name}_drv_video.so`
  files.
- `LIBVA_DRIVER_NAME` — force a specific driver (`iHD`, `i965`,
  `radeonsi`, `nouveau`, `nvidia`).

## libvdpau

YAML stub: [`components/libvdpau.yaml`](components/libvdpau.yaml).

The Video Decode and Presentation API for Unix loader. Owns
`libvdpau.so.1`. Same dispatch model as libva but with different
defaults: dlopens `${VDPAU_DRIVER_PATH}/libvdpau_${driver}.so.1`,
where the default path is `/run/opengl-driver/lib/vdpau/`.

Per-vendor drivers are documented in
[`04-video.md`](04-video.md) §"VDPAU drivers".

Override env vars:
- `VDPAU_DRIVER_PATH` — directory containing
  `libvdpau_${name}.so.1` files.
- `VDPAU_DRIVER` — force a specific driver (`nvidia`, `radeonsi`,
  `nouveau`, `va_gl`).
