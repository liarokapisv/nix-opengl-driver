# 02 — Mesa (Tier 3)

Mesa is the open-source userspace for every non-NVIDIA GPU: Intel,
AMD, Nouveau (open NVIDIA), and software fallbacks (Lavapipe,
swrast, llvmpipe). One nixpkgs derivation, `pkgs.mesa`, ships
GL+Vulkan+VAAPI+VDPAU+GBM+Vulkan-layers for all of those vendors in
a single output.

Mesa is the single largest contributor of files to
`/run/opengl-driver`. The recipe **always** includes it (even on
NVIDIA-only hosts) because some non-NVIDIA apps fall back to
`libGLX_mesa.so` / `libEGL_mesa.so` for software rendering when no
hardware vendor is selected.

YAML stub: [`components/mesa.yaml`](components/mesa.yaml).

## Outputs

In current nixpkgs (`nixos-24.11`), `pkgs.mesa` produces a single
default output containing both the libraries and the drivers. The
historical split outputs `mesa.drivers` and `mesa.osmesa` are gone /
deprecated: `mesa.drivers` was merged back into the main output
because the build-time path baking made the split brittle, and the
nixpkgs `hardware.graphics.package` default is `pkgs.mesa` (not
`pkgs.mesa.drivers`).

**Rule for new recipe code**: reference `pkgs.mesa`, never
`pkgs.mesa.drivers`. The latter still resolves on some channels but
is deprecated and emits a warning. See
[`09-deprecated.md`](09-deprecated.md) §"`mesa.drivers` output".

`pkgs.mesa.opencl` is a separate output specifically for the
Clover/RustiCL OpenCL stack; it is opt-in via
`hardware.graphics.extraPackages = [ pkgs.mesa.opencl ]`. Covered in
[`05-compute.md`](05-compute.md) §"OpenCL".

## What `pkgs.mesa` installs into the farm

### DRI drivers — `lib/dri/*.so`

The OpenGL backends loaded by `libGLX_mesa.so` via `libgallium-*.so`.
Each `_dri.so` is a Gallium pipe driver wrapped in the DRI loader
interface.

| File | Hardware | Notes |
|---|---|---|
| `iris_dri.so` | Intel Gen8+ (Broadwell and newer) | Current Intel GL driver. |
| `crocus_dri.so` | Intel Gen4–Gen7 (older) | Replaced the legacy `i965` GL driver. |
| `radeonsi_dri.so` | AMD GCN (Southern Islands+) | AMD's primary GL driver. |
| `nouveau_dri.so` | NVIDIA (open kernel) | Used with Nouveau; deprecated in favor of NVK for newer cards. |
| `swrast_dri.so` | CPU fallback | Software rasterizer; the no-GPU path. |
| `kms_swrast_dri.so` | CPU + KMS | Software rasterizer that still uses KMS for display. |
| `zink_dri.so` | Any Vulkan-capable GPU | OpenGL implemented on top of Vulkan. |

### Vulkan ICDs — `lib/libvulkan_*.so` + `share/vulkan/icd.d/*.json`

| File | Driver name | Hardware |
|---|---|---|
| `libvulkan_intel.so` | ANV | Intel Gen8+. |
| `libvulkan_radeon.so` | RADV | AMD GCN+. |
| `libvulkan_nouveau.so` | NVK | NVIDIA via open kernel (Turing+ for full support). |
| `libvulkan_lvp.so` | Lavapipe | CPU fallback; useful for CI and headless validation. |

Each ships a matching JSON manifest in `share/vulkan/icd.d/`. The
loader (`libvulkan.so.1`) reads them at instance creation.

### glvnd providers — `lib/libGLX_mesa.so.0`, `lib/libEGL_mesa.so.0`

The vendor implementations that `libglvnd` selects for non-NVIDIA
hardware. Registered via `share/glvnd/egl_vendor.d/50_mesa.json`.

### GBM — `lib/libgbm.so.1`

Generic Buffer Management. Used by Wayland compositors and by EGL's
`EGL_KHR_platform_gbm`. Mesa is the only GBM provider in the
ecosystem; NVIDIA used to require its own EGL+GBM bridge
(`libnvidia-egl-gbm`) — see [`06-window-system.md`](06-window-system.md).

### VAAPI drivers — `lib/dri/*_drv_video.so`

- `radeonsi_drv_video.so` — AMD H.264/H.265/AV1 en/decode via UVD/VCE/VCN.
- `nouveau_drv_video.so` — NVIDIA H.264 decode via Nouveau (limited).

Intel VAAPI drivers come from separate packages
(`intel-media-driver`, `intel-vaapi-driver`); see
[`04-video.md`](04-video.md).

### VDPAU drivers — `lib/vdpau/libvdpau_*.so.1`

- `libvdpau_radeonsi.so.1` — AMD VDPAU implementation.
- `libvdpau_nouveau.so.1` — Nouveau VDPAU implementation.

NVIDIA's `libvdpau_nvidia.so` ships with the proprietary driver,
not with Mesa.

### Vulkan layers — `share/vulkan/{explicit,implicit}_layer.d/`

- `VkLayer_MESA_overlay` — fps/frametime overlay (implicit;
  opt-in via `MESA_OVERLAY_CONFIG`).
- `VkLayer_MESA_device_select` — multi-GPU selection helper
  (implicit; reads `MESA_VK_DEVICE_SELECT`).

Plus a couple of Mesa-internal debug layers that are not interesting
for the recipe.

### drirc.d configs — `share/drirc.d/*.conf`

Per-application Mesa configuration overrides. Mesa parses these at
context creation to apply per-game workarounds (force-enable
extensions, disable broken optimizations, etc.). Ship as-is from the
nixpkgs Mesa build.

## AMDVLK as an alternative AMD Vulkan ICD

YAML stub: [`components/amdvlk.yaml`](components/amdvlk.yaml).

AMD ships a second, separate Vulkan ICD called AMDVLK (open source
since 2018, distinct from the proprietary AMDGPU-PRO Vulkan that was
removed — see [`09-deprecated.md`](09-deprecated.md) §"AMDGPU-PRO").
It coexists with RADV: with both in `extraPackages`, the loader sees
two AMD Vulkan ICDs, and the user picks at runtime via
`AMD_VULKAN_ICD=AMDVLK` or `AMD_VULKAN_ICD=RADV`. Default is RADV.

When to include AMDVLK in the recipe: when the user is doing
production rendering work on a Radeon Pro and wants AMD's officially
supported ICD; for everything else (gaming, desktop apps, CI), RADV
is the right answer.

## What Mesa needs from the kernel (not in farm; for context)

| User-space backend | Kernel module |
|---|---|
| `iris_dri.so`, `crocus_dri.so`, ANV | `i915` (Gen8–Gen12) / `xe` (Xe2+ / Lunar Lake+) |
| `radeonsi_dri.so`, RADV | `amdgpu` |
| `nouveau_dri.so`, NVK | `nouveau` (or `nvidia-open` with the open-kernel-module subset) |
| Software fallbacks | none — uses CPU directly |

Device nodes:
- `/dev/dri/cardN` — DRM master / KMS device.
- `/dev/dri/renderDN` — render-only device (no KMS). Used by
  containers and rootless apps.

These device nodes aren't in the farm — they're created by `udev`
when the kernel module probes. The recipe assumes they exist; if
they don't, no userspace farm content can help.
