# Linux Graphics Stack — Knowledge Base

This tree is the in-repo map of the Linux userspace graphics stack that
`/run/opengl-driver` exists to serve. It is a *companion* to
[`DESIGN.md`](../../DESIGN.md): `DESIGN.md` says **why** the tool is
shaped the way it is; this tree enumerates **what** the tool builds
out of, layer by layer, component by component.

Audience: anyone extending the recipe (`src/recipe.rs`,
`src/nix_expr.rs`, `src/recipe.rs`) or auditing the
farm output. New contributors should read this end-to-end before
proposing recipe changes.

## Layer graph

The farm has four entry-point dispatchers; each routes a call from
an application down through a vendor ICD to the kernel driver.
Everything above the dotted line lives in `/run/opengl-driver`;
everything below it is the kernel.

```
                       ┌─────────────────────────────┐
                       │      Application (Nix)      │
                       │   links libGL / libvulkan / │
                       │   libOpenCL / libva /       │
                       │   libvdpau via RUNPATH      │
                       └──────────────┬──────────────┘
                                      │
   ┌───────────────┬──────────────────┼──────────────────┬──────────────────┐
   │               │                  │                  │                  │
   ▼               ▼                  ▼                  ▼                  ▼
┌────────┐   ┌────────────┐    ┌────────────┐    ┌────────────┐    ┌────────────┐
│libglvnd│   │vulkan-     │    │ocl-icd     │    │libva       │    │libvdpau    │
│libGL.so│   │loader      │    │libOpenCL.so│    │libva.so.2  │    │libvdpau.so │
│libGLX  │   │libvulkan.  │    │            │    │            │    │            │
│libEGL  │   │so.1        │    │            │    │            │    │            │
└───┬────┘   └─────┬──────┘    └─────┬──────┘    └─────┬──────┘    └─────┬──────┘
    │              │                 │                 │                 │
    │ reads:       │ reads:          │ reads:          │ dlopens:        │ dlopens:
    │ share/glvnd/ │ share/vulkan/   │ /etc/OpenCL/    │ lib/dri/        │ lib/vdpau/
    │ egl_vendor.d/│ icd.d/*.json    │ vendors/*.icd   │ ${drv}_drv_     │ libvdpau_
    │ *.json       │                 │                 │ video.so        │ ${drv}.so.1
    ▼              ▼                 ▼                 ▼                 ▼
┌──────────────────────────────────────────────────────────────────────────────┐
│ Vendor ICDs (one row per vendor)                                             │
│                                                                              │
│ Mesa     │ libGLX_mesa  │ libvulkan_intel/radeon/   │ libRusticlOpenCL │     │
│          │ libEGL_mesa  │ nouveau/lvp                                  │     │
│          │ DRI: iris/   │                            │                  │     │
│          │ radeonsi/    │                            │                  │     │
│          │ nouveau      │                            │                  │     │
│ Intel    │              │                            │ libigdrcl (NEO)  │     │
│          │              │                            │ libintelocl      │     │
│          │              │                            │ libze_intel_gpu  │     │
│ AMD      │              │ libamd_icd64 (AMDVLK opt)  │ libamdocl64      │     │
│          │              │                            │ (rocm clr.icd)   │     │
│ NVIDIA   │ libGLX_nvidia│ nvidia_icd.json + driver   │ libnvidia-opencl │     │
│ (Tier 1) │ libEGL_nvidia│ libs                       │                  │     │
└──────────────────────────────────┬───────────────────────────────────────────┘
                                   │
- - - - - - - - - - - - - - - - - -│- - - - - - - - - - - - - - - - - - - - - -
                                   ▼
                       ┌─────────────────────────┐
                       │   Kernel DRM/KMS layer  │
                       │   /dev/dri/cardN        │
                       │   /dev/dri/renderDN     │
                       │   /dev/nvidia*          │
                       └─────────────────────────┘
```

VAAPI/VDPAU drivers actually live inside Mesa for AMD/Nouveau and in
separate packages for Intel (`intel-media-driver`, `intel-vaapi-driver`)
and NVIDIA (`nvidia-vaapi-driver` bridges VAAPI to `libnvcuvid`). See
[`04-video.md`](04-video.md).

## Reading order

| File | Topic |
|---|---|
| [`00-overview.md`](00-overview.md) | Tier model recap, libc-ABI rule, glossary. Start here. |
| [`01-dispatch.md`](01-dispatch.md) | Tier 2: the loaders/dispatchers (libglvnd, vulkan-loader, ocl-icd, libdrm, libva, libvdpau). |
| [`02-mesa.md`](02-mesa.md) | Tier 3: Mesa as a single derivation — DRI, ANV/RADV/NVK/Lavapipe, VAAPI, layers, RustiCL. |
| [`03-nvidia.md`](03-nvidia.md) | Tier 1: NVIDIA userspace, `NixpkgsMkDriver` vs `HostBindMount`, the do-not-bind-mount libc list. |
| [`04-video.md`](04-video.md) | VAAPI / VDPAU / NVENC / NVDEC ecosystem and per-vendor drivers. |
| [`05-compute.md`](05-compute.md) | OpenCL ICDs, Level Zero, CUDA driver-vs-runtime split, ROCm. |
| [`06-window-system.md`](06-window-system.md) | egl-wayland, egl-gbm, libXNVCtrl, Vulkan layers (validation, MangoHud, gamescope). |
| [`07-32bit.md`](07-32bit.md) | `pkgsi686Linux` parallel farm — Steam, Wine/Proton. |
| [`08-nixos-options.md`](08-nixos-options.md) | Authoritative map of every NixOS `hardware.graphics.*` and `hardware.nvidia.*` option that touches the farm. |
| [`09-deprecated.md`](09-deprecated.md) | Historical / removed: `hardware.opengl.*`, AMDGPU-PRO, bumblebee, pre-glvnd era. |

Per-component machine-readable stubs live under
[`components/`](components/) — schema documented in
[`components/_schema.md`](components/_schema.md).

## Component index

| Component | Tier | Sourcing | Purpose |
|---|---|---|---|
| [amdvlk](components/amdvlk.yaml) | 3 | nixpkgs | Alternative AMD Vulkan ICD (coexists with Mesa RADV). |
| [egl-gbm](components/egl-gbm.yaml) | 3 | nixpkgs | NVIDIA EGL-on-GBM platform plugin for Wayland compositors. |
| [egl-wayland](components/egl-wayland.yaml) | 3 | nixpkgs | NVIDIA EGL-on-Wayland platform plugin. |
| [gamescope-wsi](components/gamescope-wsi.yaml) | 3 | nixpkgs | Vulkan WSI shim layer used by Valve's `gamescope`. |
| [intel-compute-runtime](components/intel-compute-runtime.yaml) | 3 | nixpkgs | Intel NEO OpenCL ICD + Level Zero driver. |
| [intel-media-driver](components/intel-media-driver.yaml) | 3 | nixpkgs | Modern Intel VAAPI driver (Broadwell+). |
| [intel-ocl](components/intel-ocl.yaml) | 3 | nixpkgs | Legacy Intel CPU OpenCL ICD. |
| [intel-vaapi-driver](components/intel-vaapi-driver.yaml) | 3 | nixpkgs | Legacy Intel VAAPI driver (Haswell and older). |
| [level-zero](components/level-zero.yaml) | 2 | nixpkgs | Khronos Level Zero loader for Intel oneAPI compute. |
| [libdrm](components/libdrm.yaml) | 2 | nixpkgs | DRM userspace + per-vendor sub-libraries; propagated by Mesa. |
| [libglvnd](components/libglvnd.yaml) | 2 | nixpkgs | GL/GLX/EGL/GLES dispatch layer; selects vendor implementation. |
| [libva](components/libva.yaml) | 2 | nixpkgs | VAAPI loader (`libva.so.2`); dlopens driver `.so`s in `lib/dri/`. |
| [libvdpau](components/libvdpau.yaml) | 2 | nixpkgs | VDPAU loader (`libvdpau.so.1`); dlopens drivers in `lib/vdpau/`. |
| [libvdpau-va-gl](components/libvdpau-va-gl.yaml) | 3 | nixpkgs | VDPAU API implemented atop VAAPI+GL (Intel use case). |
| [mangohud](components/mangohud.yaml) | 3 | nixpkgs | Vulkan overlay layer (`VkLayer_MANGOHUD_overlay`). |
| [mesa](components/mesa.yaml) | 3 | nixpkgs | DRI, Vulkan ICDs (ANV/RADV/NVK/Lavapipe), VAAPI, VDPAU, layers, GBM. |
| [nvidia-vaapi-driver](components/nvidia-vaapi-driver.yaml) | 3 | nixpkgs | VAAPI driver bridging to `libnvcuvid` on NVIDIA. |
| [nvidia-x11](components/nvidia-x11.yaml) | 1 | nixpkgs-or-host-bindmount | NVIDIA userspace driver libs (kernel-locked). |
| [ocl-icd](components/ocl-icd.yaml) | 2 | nixpkgs | OpenCL ICD loader (`libOpenCL.so.1`). |
| [rocm-clr-icd](components/rocm-clr-icd.yaml) | 3 | nixpkgs | AMD ROCm OpenCL ICD (`libamdocl64.so`). |
| [vulkan-loader](components/vulkan-loader.yaml) | 2 | nixpkgs | Vulkan loader (`libvulkan.so.1`); reads ICD/layer JSON manifests. |
| [vulkan-validation-layers](components/vulkan-validation-layers.yaml) | 3 | nixpkgs | Khronos Vulkan validation layer. |

## Cross-references

**This repo:**
- [`../../DESIGN.md`](../../DESIGN.md) — architecture, libc-ABI rule, tier model authority.
- [`../../CONTRIBUTING.md`](../../CONTRIBUTING.md) — how to add a new component (and a new YAML stub) to the recipe.
- [`../../CLAUDE.md`](../../CLAUDE.md) — auto-loaded critical rules for AI contributors.
- [`../../src/recipe.rs`](../../src/recipe.rs) — `FarmRecipe` (decision layer: which packages go in for which detected driver).
- [`../../src/nix_expr.rs`](../../src/nix_expr.rs) — `FarmRecipe -> String` (programmatic Nix-expression rendering; replaces the previous Handlebars `templates/*.nix.in` files).

**Upstream:**
- NixOS `hardware.graphics` module — `nixos/modules/hardware/graphics.nix` (branch `nixos-24.11`).
- NixOS `hardware.nvidia` module — `nixos/modules/hardware/video/nvidia.nix`.
- `addDriverRunpath` setup hook — `pkgs/build-support/add-driver-runpath/`.
- NVIDIA Container Toolkit — `internal/lookup/library.go`, `internal/discover/graphics.go`, `pkg/nvcdi/driver-nvml.go`.
- `nix-gl-host` — `libraries.json` (Mesa intentionally unsupported).
- libglvnd README — dispatch model.
- Khronos Vulkan-Loader docs — `LoaderApplicationInterface.md`, `LoaderDriverInterface.md`.

## Future direction (out of scope here)

The per-component YAML stubs are designed to be machine-readable.
A follow-on project can refactor `src/recipe.rs` to consume them as
the single source of truth for "which packages belong in the recipe
for this detected hardware". That is **not** done as part of this
knowledge-base work — it is called out so contributors know the
stubs aren't just documentation prose.
