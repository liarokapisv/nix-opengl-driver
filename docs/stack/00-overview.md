# 00 — Overview

## What is `/run/opengl-driver`?

`/run/opengl-driver` is a symlink farm produced (on NixOS) by the
`hardware.graphics` module from the configured driver derivations. It
holds GPU userspace libraries — GL/Vulkan/OpenCL dispatchers, vendor
ICDs, VAAPI/VDPAU drivers, GBM backends, Vulkan layers, and the
manifest files that wire them together. Every nixpkgs binary that
links a GPU library has `/run/opengl-driver/lib` baked into its
`RUNPATH` at build time by the `addDriverRunpath` setup hook
(formerly `addOpenGLRunpath`; renamed in nixpkgs 24.11). The path is
a convention shared across all GPU-touching derivations.

On NixOS the farm appears automatically. On any other Linux host
running nixpkgs binaries, the path is empty or missing and GPU apps
fail to find their drivers. **`nix-opengl-driver` (this tool) is the
non-NixOS replacement for the `hardware.graphics` module** — it
detects what the host needs, builds an equivalent buildEnv, and
symlinks it at `/run/opengl-driver` so nixpkgs binaries Just Work.

## The tier model

Every component that could go in the farm belongs to exactly one of
four tiers. The tier determines where the artifact comes from. The
authoritative table (from
[`../../DESIGN.md`](../../DESIGN.md) §"Tier classification of GPU
userspace") is reproduced here for offline reference:

```
Tier 1  Kernel-ABI-locked       Source: HOST (NVIDIA mkDriver from nixpkgs
        NVIDIA driver libs,             OR host bind-mount)
        /dev/nvidia*, /dev/dri/*
        Must match the running kernel module.

Tier 2  Loader / dispatch       Source: nixpkgs
        libglvnd (libGL/GLX/EGL),       Always.
        vulkan-loader,
        ocl-icd, libdrm,
        libva, libvdpau loaders.

Tier 3  Mesa stack              Source: nixpkgs
        Mesa GLX/EGL/GBM,               NEVER host (libc-coupled).
        DRI drivers,
        Mesa Vulkan ICDs,
        VA-API drivers,
        Vulkan layers.

Tier 4  App closure             Not our problem.
        libcudart, cuDNN, NCCL,         Bundled with the application
        TensorRT.                        (PyTorch, TF, etc.).
```

Why these tiers exist: each one has a different *sourcing rule* and a
different *cadence of change*. Tier 1 changes when the kernel module
changes (driver upgrade); Tier 2/3 change when nixpkgs is updated;
Tier 4 changes when the application is rebuilt. Treating them
uniformly leads to subtle breakage — e.g. trying to update Tier 1
without re-detecting the kernel module version, or trying to
host-source Tier 3 and hitting the libc-ABI wall.

## The libc-ABI invariant

The single load-bearing rule for what may enter
`/run/opengl-driver/lib`:

> **Contents must be loadable into a Nix process without ABI
> conflicts.**

A library qualifies if it is **Nix-built** (closure resolves to
`/nix/store/...`) OR is **NVIDIA's driver userspace** (engineered to
use only the libc public ABI so it can be loaded into containers with
any libc — the same property `nvidia-container-toolkit` and
`nix-gl-host` rely on).

A library does **not** qualify if it is **distro-built** (Ubuntu /
Fedora / Arch / Debian Mesa). It links against host glibc internals
(`GLIBC_PRIVATE` symbols, e.g. `__nptl_change_stack_perm`) and
crashes the moment it is loaded into a Nix process. The failure mode
is silent and runtime-only — no build-time signal.

Practical consequences:
- Mesa is **always** sourced from nixpkgs. Always.
- `libglvnd`, `vulkan-loader`, `ocl-icd`, `libdrm`, `libva`,
  `libvdpau`, VA-API drivers, OpenCL ICDs — **always nixpkgs**.
- NVIDIA's userspace is the **only** exception where a host-sourced
  bind-mount is valid (and even then, the libc family must be skipped
  — see [`03-nvidia.md`](03-nvidia.md) for the explicit do-not-mount
  list).

Full rationale: [`../../DESIGN.md`](../../DESIGN.md) §"The libc-ABI
invariant".

## NixOS provenance — every component maps to an option

Every component documented in this tree has exactly one of these
sourcing buckets on NixOS:

| Bucket | What goes here | Authoritative option |
|---|---|---|
| Main Mesa derivation | DRI, Vulkan ICDs, VAAPI/VDPAU (AMD+Nouveau), Vulkan layers, GBM, GLX/EGL providers | `hardware.graphics.package` (default `pkgs.mesa`) |
| Extra packages | Vendor-specific add-ons (Intel media, AMDVLK, ROCm OCL, Level Zero, libvdpau-va-gl, nvidia-vaapi-driver, …) | `hardware.graphics.extraPackages` |
| NVIDIA kernel-locked | The Tier-1 set | `hardware.nvidia.package` (which injects into `hardware.graphics.extraPackages`) |
| Implicit via Mesa propagation | `libdrm`, `libglvnd`, `vulkan-loader`, `ocl-icd`, `libva`, `libvdpau` | Pulled in as transitive deps of `pkgs.mesa` |

Full per-option details and citations: [`08-nixos-options.md`](08-nixos-options.md).

## Glossary

| Term | Meaning |
|---|---|
| **ICD** | Installable Client Driver. The vendor-specific implementation that a loader (`vulkan-loader`, `ocl-icd`, `libva`, `libvdpau`) discovers and dlopens at runtime. Registered via JSON manifests (Vulkan) or `.icd` files (OpenCL) or filename conventions (VAAPI/VDPAU). |
| **Dispatcher** | A loader library that exposes a stable public API and forwards calls to a selected vendor implementation. `libglvnd`'s `libGL.so.1` and `vulkan-loader`'s `libvulkan.so.1` are dispatchers. |
| **SONAME** | The `DT_SONAME` field embedded in a shared library — what the dynamic linker looks for. e.g. `libGL.so.1`, `libvulkan.so.1`. Stable across versions of the same library. |
| **RUNPATH** | The `DT_RUNPATH` field embedded in an ELF binary — a colon-separated list of directories the dynamic linker searches for needed libraries. Nixpkgs bakes `/run/opengl-driver/lib` into this field for GPU-touching binaries. |
| **`addDriverRunpath`** | nixpkgs setup hook (formerly `addOpenGLRunpath`, renamed in 24.11) that injects `/run/opengl-driver/lib` into RUNPATH at build time. Runs in `postFixup`. The CUDA team's `autoAddDriverRunpathHook` is the corresponding `buildInputs`-style wrapper. |
| **glvnd** | GL Vendor-Neutral Dispatch, the Khronos-blessed dispatcher for GL/GLX/EGL/GLES. Since ~2017 the standard way every distro provides `libGL.so.1`. Replaces the pre-glvnd era where Mesa and NVIDIA fought over who owned the SONAME. See [`09-deprecated.md`](09-deprecated.md). |
| **GBM** | Generic Buffer Management. The buffer-allocator API used by Wayland compositors and by `egl-platform-gbm`. Provided by Mesa as `libgbm.so.1`. |
| **KMS** | Kernel Mode Setting. The kernel interface for setting display modes. Lives in the kernel (driver-side: `i915`, `amdgpu`, `nouveau`, `nvidia-drm`), not the farm; mentioned here because GBM + KMS is the standard non-X path to a display surface. |
| **DRM-prime** | DMA-BUF-based GPU buffer sharing between two GPUs. Used by NVIDIA's `prime.offload` / `prime.sync` for hybrid laptops. Not in farm scope; configured via `hardware.nvidia.prime.*`. |
| **kernel-locked** | A library whose ABI must exactly match a kernel module — typically the NVIDIA proprietary userspace, whose internal interfaces with the `nvidia.ko` module change between driver releases. Tier 1's defining property. |
| **bind-mount** | A read-only filesystem mount that exposes a path from one location at another. Used by `nvidia-container-toolkit` and (future-work) `nix-opengl-driver`'s `HostBindMount` NVIDIA-source strategy to expose host `/usr/lib/x86_64-linux-gnu/libnvidia-*` into the farm. |
| **libgcc_s / libstdc++ ABI** | C++ standard library ABI. Less treacherous than glibc's `GLIBC_PRIVATE` boundary (the public C++ ABI is stable) but a common gotcha when mixing host-built and nixpkgs-built libs. Not currently a problem because the farm contents are all-nixpkgs or NVIDIA-userspace; flagged here in case `HostBindMount` ever pulls a transitive C++ dep. |
