# Design Notes

This document records *why* the project is shaped the way it is — the
decisions made, the alternatives rejected, and the things deliberately
deferred.

## The problem

Nixpkgs binaries that use a GPU (anything linking `libGL`, `libEGL`,
`libvulkan`, `libcuda`, …) have **`/run/opengl-driver/lib` baked into
their `RUNPATH` at build time**. The path is a convention shared across
all GPU-touching nixpkgs derivations.

On NixOS, that path is a symlink farm produced by the
`hardware.graphics` module from the configured driver derivations. On
**any non-NixOS Linux host with Nix installed**, the path is empty (or
missing entirely), and nixpkgs GPU apps fail to find their drivers.

## Why this approach beats the alternatives

### nixGL (`github.com/nix-community/nixGL`)

Wraps applications with environment-variable injection
(`LD_LIBRARY_PATH`, `LIBGL_DRIVERS_PATH`, `__GLX_VENDOR_LIBRARY_NAME`,
etc.). The user runs `nixGLIntel my-app` instead of `my-app`.

Problems:
- **Not respected by all applications**, especially pre-wrapped ones,
  apps that re-exec, and any process that forks into a child without
  preserving env.
- **Doesn't propagate cleanly** across spawned processes (Steam, Lutris,
  systemd user services).
- **Intrusive** — every invocation must be wrapped.
- **Can pull host libc** if `LD_LIBRARY_PATH` is set too broadly,
  producing `GLIBC_PRIVATE` symbol-mismatch errors.

### nix-gl-host (`github.com/numtide/nix-gl-host`)

Same conceptual approach as nixGL but copies host NVIDIA libraries into
a cache directory, runs `patchelf` to rewrite their RUNPATH, and sets
`LD_LIBRARY_PATH` to that cache. More principled than nixGL but **Mesa
is explicitly unsupported** (their README marks Mesa ❌ across all APIs).

Same env-var-propagation problems as nixGL.

### nix-system-graphics (`github.com/soupglasses/nix-system-graphics`)

Declaratively builds a `/run/opengl-driver` farm via
[system-manager](https://github.com/numtide/system-manager) configured
through Nix modules.

Problems:
- **Requires installing system-manager** as a prerequisite.
- **Requires manual configuration** to specify which packages go in the
  farm and which NVIDIA version to use.
- **No automatic NVIDIA version detection** — the user must hand-pin.

### `hostgpu` discovery + `hostgpu-nix-driver` symlink farm (sibling project)

`hostgpu` is a Rust library that inspects the host's GPU userspace and
returns a structured `Inventory`. `hostgpu-nix-driver` was a sibling
crate that tried to **symlink the discovered host artifacts directly
into `/run/opengl-driver/lib`**.

This is the architecture we tried first and abandoned. Two fatal flaws:

1. **Host distro Mesa is unloadable in Nix processes** — the Ubuntu
   24.04 canary exposed `__nptl_change_stack_perm: GLIBC_PRIVATE`
   errors because Ubuntu's `libvulkan_radeon.so` was linked against
   Ubuntu's glibc, and Nix processes use Nix's glibc.
2. **Trying to "fix" this with `LD_LIBRARY_PATH` pulls the host libc
   into the Nix process** — making the problem worse, not better.

The fundamental issue: a symlink to a host distro lib doesn't change
that lib's libc dependency. The lib still needs the libc it was built
against.

`hostgpu` (the discovery library) is still useful for diagnostic and
inventory consumers, but it's the wrong shape for building
`/run/opengl-driver`. The `hostgpu-nix-driver` crate is deprecated.

### Our approach: Nix-expression builder

`nix-opengl-driver` solves this differently:

1. **Detect** what the host *needs* (NVIDIA driver version, vendor of
   GPUs present, ROCm availability) — narrow, structured detection. No
   broad host-artifact discovery.
2. **Build a Nix expression** that pulls **nixpkgs-built** Mesa,
   libglvnd, vulkan-loader, etc. The expression is conditional on what
   detection found.
3. **For NVIDIA**: either use nixpkgs's `mkDriver` with a version pin
   matching `/proc/driver/nvidia/version`, **or** bind-mount the host's
   NVIDIA libs (NVIDIA's userspace is engineered for cross-libc ABI
   stability — same reason nvidia-container-toolkit can mount them into
   containers with arbitrary libc).
4. **`nix-build`** the expression; symlink the result at
   `/run/opengl-driver`.
5. **systemd-oneshot** at boot re-runs detection + build, picking up
   new NVIDIA driver versions automatically.

The farm content is **Nix-built (closure clean) or NVIDIA (ABI-stable
by design)** — never host distro Mesa. The libc ABI problem doesn't
arise.

## Authoritative upstream sources

When adding a package to the recipe, changing detection logic, or making
an architectural decision, consult these sources for ground truth. Each
is cited in commit messages and code comments via the labels listed in
[`CONTRIBUTING.md`](./CONTRIBUTING.md#vocabulary-for-citing-provenance).

### NVIDIA Container Toolkit (highest authority)

[`github.com/NVIDIA/nvidia-container-toolkit`](https://github.com/NVIDIA/nvidia-container-toolkit)

The most production-hardened reference for what NVIDIA GPU userspace
artifacts exist, where they live, and which ones must come from the
host.

- `internal/lookup/library.go` — the canonical list of host search
  paths and the NVIDIA library set.
- `internal/discover/graphics.go` — what gets mounted by default
  (Vulkan loader, EGL/Vulkan manifests, `libvulkan.so.1`).
- `pkg/nvcdi/driver-nvml.go` — the `getExplicitDriverLibraryMounts`
  set enabled via `--feature-flag enable-explicit-driver-libraries`
  (libglvnd dispatch — disabled by default).

When deciding "should this artifact come from the host?" — default to
NVCT's answer unless we have a documented reason to differ.

### nix-gl-host

[`github.com/numtide/nix-gl-host`](https://github.com/numtide/nix-gl-host)

Reference for the runtime-wrap approach to the same problem (we take
the static-farm approach). Useful for:

- Confirming Mesa is intentionally unsupported by this class of tool.
- Verifying NVIDIA library lists and transitive deps (`libdrm.so.2`,
  `libcap.so.2`, `libuuid.so.1`).
- Their patchelf RUNPATH-rewriting technique — relevant if we ever
  add `HostBindMount` for NVIDIA and observe transitive-dep failures.

### nixGL

[`github.com/nix-community/nixGL`](https://github.com/nix-community/nixGL)

The older env-var-based wrapper. Useful as a cross-reference for which
env vars apps actually consult at runtime (`LD_LIBRARY_PATH`,
`LIBGL_DRIVERS_PATH`, `LIBVA_DRIVERS_PATH`, `VDPAU_DRIVER_PATH`,
`VK_ICD_FILENAMES`, `VK_LAYER_PATH`, `__EGL_VENDOR_LIBRARY_FILENAMES`,
`__EGL_VENDOR_LIBRARY_DIRS`, `__GLX_VENDOR_LIBRARY_NAME`,
`OCL_ICD_VENDORS`). We do **not** set these in our tool — apps use
their baked-in RUNPATH — but knowing which vars consumer apps respect
is useful background.

Critically: nixGL's Mesa mode uses `pkgs.mesa` from nixpkgs, NOT the
host's Mesa. That's the same architectural decision we make.

### NixOS `hardware.graphics` module

[`github.com/NixOS/nixpkgs`](https://github.com/NixOS/nixpkgs) —
`nixos/modules/hardware/graphics.nix` (formerly `hardware/opengl.nix`,
renamed in 24.11).

The `hardware.graphics.extraPackages` option is the canonical
categorization of what belongs in `/run/opengl-driver`. Our recipe
mirrors this set conditionally based on detected hardware.

### Mesa upstream

[`gitlab.freedesktop.org/mesa/mesa`](https://gitlab.freedesktop.org/mesa/mesa)
— authoritative for Mesa-specific paths and DRI conventions.

### Local: ecosystem map

[`docs/stack/INDEX.md`](./docs/stack/INDEX.md) and its sub-pages are
the in-repo flat reference for every component this tool may put in
the farm. The upstream sources above point outward (the canonical
"what is `libnvidia-glcore.so`" question); the ecosystem map points
inward (the "what stubs do I need to add when extending the recipe"
question). Per-component machine-readable YAML stubs live under
[`docs/stack/components/`](./docs/stack/components/) — schema
documented in
[`docs/stack/components/_schema.md`](./docs/stack/components/_schema.md).

## The libc-ABI invariant

The single most important rule in the codebase:

> **Contents of `/run/opengl-driver/lib` must be loadable into a Nix
> process without ABI conflicts.**

A library qualifies if it is **Nix-built** (its closure resolves to
`/nix/store/...`) OR it is **NVIDIA's driver userspace** (which is
deliberately built to use only the libc *public* ABI so it can be
loaded into containers with any libc).

A library does NOT qualify if it is **distro-built** (Ubuntu's Mesa,
Fedora's Mesa, Arch's Mesa). It links against host glibc internals
(`GLIBC_PRIVATE` symbols) and crashes when loaded into a Nix process.

Practical consequences:

- Mesa is **always** sourced from nixpkgs. Always.
- libglvnd, vulkan-loader, ocl-icd, libdrm, libva, libvdpau, VA-API
  drivers, OpenCL ICDs — **always nixpkgs**.
- NVIDIA's userspace is the **only exception** where host-sourced is
  valid. Two viable strategies exist:
  - `NixpkgsMkDriver`: nixpkgs `linuxPackages.nvidiaPackages.mkDriver`
    with `version + sha256` matching the host kernel module.
    Reproducible; may not be available for bleeding-edge driver
    versions.
  - `HostBindMount`: copy/symlink host NVIDIA libs + a narrow set of
    non-libc transitive deps (`libdrm`, `libcap`, `libuuid`). Same
    approach as `nvidia-container-toolkit` and `nix-gl-host`. Always
    matches the kernel module; needs care to skip `libc`/`libpthread`/
    `libdl`/`libm`/`librt`/`libresolv`/`libnsl` (those would conflict).

## Tier classification of GPU userspace

Used by `src/recipe.rs` to drive package selection:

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

This mirrors how `nvidia-container-toolkit` thinks about mount sets:
NVIDIA tier from host, everything else from container/closure.

## NixOS `hardware.graphics` mapping

Every package in the recipe maps to one of: a NixOS-default derivation,
a dispatch-layer derivation, or a "tier 1 host artifact" (NVIDIA only).
The table below is authoritative; extend it (don't drift from it) when
adding entries.

| Artifact | Derivation | NixOS option |
|---|---|---|
| `libGL.so.1`, `libGLX.so.0`, `libEGL.so.1`, `libOpenGL.so.0`, `libGLESv2.so.2` | `libglvnd` | implicit via `hardware.graphics.package` |
| `libvulkan.so.1` | `vulkan-loader` | implicit via `hardware.graphics.package` |
| `libOpenCL.so.1` | `ocl-icd` | implicit via `hardware.graphics.package` |
| `libGLX_mesa.so.0`, `libEGL_mesa.so.0`, libgbm, Mesa DRI/Vulkan ICDs, Mesa Vulkan layers | `mesa` | `hardware.graphics.package` (default `pkgs.mesa`) |
| `libdrm.so.2` | `libdrm` | `hardware.graphics.package` (propagated by mesa) |
| `libva.so.2` | `libva` | implicit; VA-API drivers in `extraPackages` |
| VA-API drivers | `intel-media-driver`, `mesa`, `vaapiVdpau` | `hardware.graphics.extraPackages` |
| `libvdpau.so.1` | `libvdpau` | dependency of VDPAU drivers |
| VDPAU bridges | `libvdpau-va-gl`, `vaapiVdpau` | `hardware.graphics.extraPackages` |
| OpenCL ICDs | `mesa.opencl`, `rocmPackages.clr.icd`, `intel-compute-runtime` | `hardware.graphics.extraPackages` |
| `libGLX_nvidia.so.0`, `libEGL_nvidia.so.0`, `libcuda.so.1`, `libnvidia-ml.so.1`, NVIDIA Vulkan ICD, NVIDIA EGL vendor | `linuxPackages.nvidiaPackages.mkDriver { version, sha256 }` **or** host bind-mount | `hardware.nvidia.package` (NixOS) |
| `/dev/nvidia*`, `/dev/nvidiactl` | NVIDIA kernel module | `hardware.nvidia.enable` |
| 32-bit equivalents under `/run/opengl-driver-32/lib` | `pkgsi686Linux.*` | `hardware.graphics.package32` + `extraPackages32` |

## Architecture invariants

These shape every decision in `src/recipe.rs`, `src/nix_expr.rs`, and the
detection module. Re-read before changing the package set or the recipe
selection logic.

### Recipe selection

- **Dispatch vs implementation.** `libglvnd` / `vulkan-loader` /
  `ocl-icd` are dispatch layers that **search** `/run/opengl-driver`
  (their nixpkgs versions are patched to look there). The recipe must
  put both the dispatch layer AND the vendor implementations into the
  buildEnv.
- **Mesa ships everything in one output.** `mesa.drivers` is
  deprecated. Iris, radeonsi, nouveau, swrast, all Vulkan ICDs, GBM,
  GLX/EGL providers, VA-API drivers, and Vulkan layers all come from
  the main `mesa` derivation.
- **NVIDIA is a privileged exception.** It is not in
  `hardware.graphics.extraPackages` on NixOS — it has its own
  `hardware.nvidia` module due to kernel-module integration. The
  recipe uses either `mkDriver` from nixpkgs or a host bind-mount;
  never anything else.
- **NVIDIA driver version must match the kernel module.** Read from
  `/proc/driver/nvidia/version` at detect time; rebuild the farm
  whenever the version changes. The systemd-oneshot service handles
  this on boot.

### Discovery paths

- **Vulkan ICD discovery.** `vulkan-loader` is patched in nixpkgs to
  read from `/run/opengl-driver/share/vulkan/icd.d/`. The buildEnv
  must populate that path; nixpkgs's `mesa` derivation already places
  the ICDs correctly so `buildEnv` automatically merges them under
  `share/`.
- **GLVND EGL vendor discovery.** Same pattern via
  `/run/opengl-driver/share/glvnd/egl_vendor.d/`.

### Build and persistence

- **One `nix-build` invocation per detection.** No incremental
  updates; rebuild the whole farm when detection changes.
- **No env vars set by us at runtime.** Apps use their baked-in
  RUNPATH.
- **No symlinks to host distro libs in the farm output**, except the
  narrow NVIDIA tier (when `HostBindMount` is the active strategy).
- **Persistence via systemd-oneshot at boot** — picks up new NVIDIA
  versions automatically by re-running detection + build.
- **State file** at `/var/lib/nix-opengl-driver/state.json` records
  the last-active store path so we can detect when a rebuild is
  needed (and so `uninstall` can clean up).

### Multi-arch

- **32-bit support is parallel.** Every primary artifact has an i686
  counterpart in `pkgsi686Linux.*` at `/run/opengl-driver-32/lib`. The
  recipe should include both 64-bit and 32-bit buildEnv outputs.

## NVIDIA version detection

`/proc/driver/nvidia/version` contains a line of the form:

```
NVRM version: NVIDIA UNIX x86_64 Kernel Module  535.183.01  ...
```

We parse the version token via a narrow regex. That version is the
**ground truth** for the kernel module ABI — any userspace we install
must match this version exactly.

When the host's kernel module updates (driver upgrade, system update),
the systemd-oneshot service re-runs detection at next boot, notices
the version change, and rebuilds the farm. The state file
(`/var/lib/nix-opengl-driver/state.json`) records the last-active
version + store path so we can detect change without re-running the
expensive `nix-build`.

## Systemd persistence model

The farm at `/run/opengl-driver` lives on `tmpfs` — it's gone on every
reboot. To re-create it:

1. **tmpfiles.d rule** creates the empty `/run/opengl-driver`
   directory at boot.
2. **systemd-oneshot service** (`nix-opengl-driver.service`,
   `WantedBy=multi-user.target`, `After=nix-daemon.socket
   local-fs.target`) runs `nix-opengl-driver sync` — which detects
   current NVIDIA version, ensures a matching farm exists in
   `/nix/store`, atomically swaps the `/run/opengl-driver` symlink.
   `nix-daemon.socket` is required for `nix build`; `local-fs.target`
   guards against hosts where `/nix` lives on a mounted (non-root)
   filesystem.

For non-systemd inits: deferred. The CLI is usable manually without
systemd integration.

## Farm output layout

The buildEnv output should structurally match NixOS's
`/run/opengl-driver`:

```
/run/opengl-driver/
├── lib/
│   ├── *.so                          (GLVND providers, Vulkan ICDs, NVIDIA libs)
│   ├── dri/*.so                       (DRI drivers + kmsro display backends)
│   └── gbm/*.so                       (GBM backends)
├── share/
│   ├── vulkan/icd.d/*.json           (Vulkan ICD manifests)
│   ├── vulkan/explicit_layer.d/*.json
│   ├── vulkan/implicit_layer.d/*.json
│   ├── glvnd/egl_vendor.d/*.json     (EGL vendor manifests)
│   └── drirc.d/*.conf                 (Mesa per-app config overrides)
└── bin/mesa-*-control.py             (Mesa Vulkan layer control scripts)

/run/opengl-driver-32/                 (iff Steam/Wine support — 32-bit)
└── (mirror of above with pkgsi686Linux.* derivations)
```

This layout is verified against:
- Live NixOS hosts (the source of truth — `hostgpu/tests/canary`
  proved 1:1 parity with NixOS's `hardware.graphics` output).
- `nvidia-container-toolkit`'s mount target paths.
- `nix-gl-host`'s known-good paths.

## Codebase layout

```
src/
  main.rs           — CLI dispatcher
  cli.rs            — clap command enum + flags
  detect.rs         — host detection (NVIDIA via /proc; /dev/dri/* scan
                      and /sys/class/drm vendor IDs + /dev/kfd are pending)
  recipe.rs         — Driver → FarmRecipe (decides what packages to
                      include; expanding to HostSummary is pending)
  nix_expr.rs       — FarmRecipe → Nix expression string (programmatic
                      Rust; replaces the previous Handlebars templates)
  build.rs          — render + `nix-build` invocation
  hash_store.rs     — version → sha256 cache for NVIDIA mkDriver
  service.rs        — systemd unit generation/install
  tmpfiles.rs       — tmpfiles.d rule generation/install
  state.rs          — JSON state file (detected driver, active store path)
  utils.rs          — GC-root symlink management
```

The Handlebars-based `templates/*.nix.in` files have been removed; the
Nix expression is rendered from `src/nix_expr.rs` directly. Future
structural variation (conditional packages, 32-bit parallel farm) is
driven by `FarmRecipe` rather than text substitution.

## Out of scope

Deliberately deferred:

- **Multi-vendor mixed configurations** (hybrid AMD/NVIDIA laptops,
  external GPU swapping). Single-active-vendor is assumed.
- **Non-systemd inits** (OpenRC, runit, dinit, s6). The README declares
  this as future work; expecting community contributions.
- **Building NVIDIA driver from source**. Use nixpkgs `mkDriver` or
  host bind-mount only.
- **CDI spec generation** (OCI Container Device Interface). Different
  consumer shape; lives outside this project. The sibling `hostgpu`
  workspace is a more natural home.
- **Runtime hot-swap** of `/run/opengl-driver` between farms without
  re-running apps. Out of scope — apps that need fresh state should
  restart.
- **Patchelf-based RUNPATH rewriting** for host NVIDIA libs.
  Not implemented in v1; if `HostBindMount` exhibits transitive-dep
  resolution issues in the wild, this becomes the fix (it's what
  `nix-gl-host` does for the same case).

## Cross-reference: sibling projects

### `~/development/personal/hostgpu/`

Read-only inspection library. **Not a farm builder** (its `hostgpu-nix-driver`
crate is deprecated in that role). Useful for:

- CDI spec generation (potential future consumer).
- Diagnostic tools ("show me everything GPU on this host").
- NixOS-only farm regression testing.

If you need to know "what GPU userspace artifacts are present on this
host?", `hostgpu` answers it. If you need
`/run/opengl-driver` to actually exist on a non-NixOS host,
**`nix-opengl-driver`** (this project) is the answer.

The library knowledge in `hostgpu/src/manifest/` and `hostgpu/src/paths.rs`
is a useful reference for what artifacts we should produce. We do **not**
depend on the `hostgpu` crate directly — instead, we port the slim
subset of detection knowledge we need into `src/detect.rs`. This keeps
the two projects independently buildable and lets each evolve at its
own pace.
