# 08 — NixOS module options that touch the farm

This page is the authoritative mapping of NixOS `hardware.*` module
options to the components in this knowledge base. The mapping is
intentionally narrow: only options that *contribute files to the
farm* are documented here. Options that configure the kernel
module, Xorg, or systemd services are excluded — listed at the end
so contributors don't waste time mapping them.

## The 24.11 rename: `hardware.opengl.*` → `hardware.graphics.*`

NixOS renamed the module in release `nixos-24.11` (PR
[NixOS/nixpkgs#320228](https://github.com/NixOS/nixpkgs/pull/320228),
tracking issue
[NixOS/nixpkgs#141803](https://github.com/NixOS/nixpkgs/issues/141803)).

| Old name (≤24.05) | New name (24.11+) | Change |
|---|---|---|
| `hardware.opengl.enable` | `hardware.graphics.enable` | Rename. |
| `hardware.opengl.driSupport` | *(removed)* | No-op; DRI is always on. |
| `hardware.opengl.driSupport32Bit` | `hardware.graphics.enable32Bit` | Rename + semantic clarification. |
| `hardware.opengl.s3tcSupport` | *(removed)* | S3TC always on in modern Mesa. |
| `hardware.opengl.package` | `hardware.graphics.package` | Rename. |
| `hardware.opengl.package32` | `hardware.graphics.package32` | Rename. |
| `hardware.opengl.extraPackages` | `hardware.graphics.extraPackages` | Rename. |
| `hardware.opengl.extraPackages32` | `hardware.graphics.extraPackages32` | Rename. |

The old name is still accepted via a `mkRenamedOptionModule` shim in
`nixos/modules/hardware/graphics.nix`, but emits a deprecation
warning. New documentation and recipe code should use the new
names exclusively. Historical context: [`09-deprecated.md`](09-deprecated.md).

## `hardware.graphics` option-by-option

Source of truth: `nixos/modules/hardware/graphics.nix` on branch
`nixos-24.11`. The module is small — well under 100 lines — and
worth reading directly.

| Option | Type | Default | Effect | Typical YAML stubs added |
|---|---|---|---|---|
| `enable` | bool | `false` | Master switch. When true, creates the systemd-tmpfiles `L+` rule that symlinks `/run/opengl-driver → ${buildEnv …}`. | (the buildEnv itself) |
| `enable32Bit` | bool | `false` | Same for `/run/opengl-driver-32`. | (see [`07-32bit.md`](07-32bit.md)) |
| `package` | package (internal) | `pkgs.mesa` | The main 64-bit content. The whole farm is `pkgs.buildEnv` over `[cfg.package] ++ cfg.extraPackages`. | [`mesa`](components/mesa.yaml) + transitive Tier-2 (libdrm, libglvnd, vulkan-loader, libva, libvdpau, ocl-icd) |
| `package32` | package (internal) | `pkgsi686Linux.mesa` | 32-bit equivalent. | [`mesa`](components/mesa.yaml) (i686) + transitive |
| `extraPackages` | list of packages | `[]` | Vendor add-ons. Concatenated into the buildEnv. | [`intel-media-driver`](components/intel-media-driver.yaml), [`intel-vaapi-driver`](components/intel-vaapi-driver.yaml), [`intel-compute-runtime`](components/intel-compute-runtime.yaml), [`intel-ocl`](components/intel-ocl.yaml), [`rocm-clr-icd`](components/rocm-clr-icd.yaml), [`amdvlk`](components/amdvlk.yaml), [`libvdpau-va-gl`](components/libvdpau-va-gl.yaml), [`nvidia-vaapi-driver`](components/nvidia-vaapi-driver.yaml), [`level-zero`](components/level-zero.yaml), [`egl-wayland`](components/egl-wayland.yaml), [`egl-gbm`](components/egl-gbm.yaml), [`mangohud`](components/mangohud.yaml), [`vulkan-validation-layers`](components/vulkan-validation-layers.yaml), [`gamescope-wsi`](components/gamescope-wsi.yaml) |
| `extraPackages32` | list of packages | `[]` | Same, i686. | 32-bit variants of the above where they exist (see [`07-32bit.md`](07-32bit.md)) |

Module mechanics: a single `pkgs.buildEnv { name = "graphics-drivers"; paths = [cfg.package] ++ cfg.extraPackages; }` produces the farm root; a `systemd.tmpfiles.settings` `L+` rule materializes it at `/run/opengl-driver`. The 32-bit side is the same recipe over `pkgsi686Linux`.

## `hardware.nvidia.*` — what touches the farm vs what doesn't

Source of truth: `nixos/modules/hardware/video/nvidia.nix` on branch
`nixos-24.11`.

The **only** contribution this module makes to the farm is two lines:

```nix
hardware.graphics.extraPackages   = [ nvidia_x11.out ];
hardware.graphics.extraPackages32 = [ nvidia_x11.lib32 ];
```

That's it. `nvidia_x11` is the Tier-1 NVIDIA package (selected by
`hardware.nvidia.package`); pushing its `out` and `lib32` outputs
into the corresponding `extraPackages*` lists is what gets the
proprietary userspace into `/run/opengl-driver`.

Everything else in `hardware.nvidia.*` does **not** touch the farm
— it configures the kernel module, Xorg, systemd services. Listed
here so contributors don't waste time mapping them:

| Option | What it actually configures |
|---|---|
| `hardware.nvidia.package` | Which `nvidia_x11` package is selected (drives the version of files pushed into `extraPackages`). |
| `hardware.nvidia.open` | Use the open-kernel-module package. Userspace is identical (see [`03-nvidia.md`](03-nvidia.md) §"`nvidia-open`"). |
| `hardware.nvidia.modesetting.enable` | Kernel module: enable DRM-KMS. |
| `hardware.nvidia.prime.{sync,offload,reverseSync}` | Xorg config + udev rules for hybrid laptops. |
| `hardware.nvidia.powerManagement.{enable,finegrained}` | systemd suspend/resume hooks. |
| `hardware.nvidia.dynamicBoost.enable` | systemd unit for `nvidia-powerd`. |
| `hardware.nvidia.forceFullCompositionPipeline` | Xorg config. |
| `hardware.nvidia.nvidiaSettings` | Install `nvidia-settings` GUI to user PATH. |
| `hardware.nvidia.nvidiaPersistenced` | systemd unit for `nvidia-persistenced`. |
| `hardware.nvidia.gsp.enable` | Enable GSP firmware (kernel module behavior). |
| `hardware.nvidia.datacenter.enable` | Use the datacenter (Tesla / vGPU) driver flavor. |

For this tool's purposes: detect NVIDIA → pull `nvidia_x11.out`
(and `.lib32` if 32-bit enabled). That's the whole story.

## `addOpenGLRunpath` → `addDriverRunpath`

Source: `pkgs/by-name/ad/addDriverRunpath/{package.nix,setup-hook.sh}`
on branch `nixos-24.11` (the nixpkgs by-name migration moved it out
of `pkgs/build-support/`; the legacy alias `addOpenGLRunpath` still
resolves for backward compat).

The build-time setup hook every GPU-touching nixpkgs derivation
uses. It runs in `postFixup` (not `fixup`, because the standard
fixup step would strip the RUNPATH the hook just added) and shells
out to `patchelf --set-rpath` to prepend `/run/opengl-driver/lib`
to every ELF binary in the output. The same hook handles the i686
case by switching to `/run/opengl-driver-32/lib` when the package
is built under `pkgsi686Linux`.

The CUDA team's companion `autoAddDriverRunpath`
(`pkgs/by-name/au/autoAddDriverRunpath/`, formerly
`autoAddOpenGLRunpathHook`) does the same job but as a
`nativeBuildInputs` entry — useful for CUDA-dependent packages
that build via Cargo / Bazel where the manual hook is hard to wire
in. Tracked in
[NixOS/nixpkgs#232420](https://github.com/NixOS/nixpkgs/issues/232420).

The rename to `addDriverRunpath` was deliberate — "OpenGL" was a
misnomer since Vulkan, OpenCL, CUDA, and VAAPI all rely on the same
hook. The legacy `addOpenGLRunpath` is kept as an alias so old
expressions keep building.

This hook is the load-bearing piece that makes the whole farm work:
without it, no nixpkgs GPU binary would know to look in
`/run/opengl-driver` at all.

## Citations

| File | Branch | Purpose |
|---|---|---|
| `nixos/modules/hardware/graphics.nix` | `nixos-24.11` | The `hardware.graphics` module. |
| `nixos/modules/hardware/opengl.nix` | `release-24.05` | Legacy `hardware.opengl` module (renamed-in-place shims). |
| `nixos/modules/hardware/video/nvidia.nix` | `nixos-24.11` | The `hardware.nvidia` module. |
| `pkgs/development/libraries/mesa/default.nix` | `nixos-24.11` | Mesa derivation; canonical for what's in `pkgs.mesa`. |
| `pkgs/by-name/ad/addDriverRunpath/package.nix` | `nixos-24.11` | RUNPATH hook derivation (current). |
| `pkgs/by-name/ad/addDriverRunpath/setup-hook.sh` | `nixos-24.11` | The actual postFixup script. |
| `pkgs/by-name/au/autoAddDriverRunpath/package.nix` | `nixos-24.11` | nativeBuildInputs wrapper. |
| `pkgs/build-support/add-opengl-runpath/` | `release-23.11` | Legacy name and path, retained as alias only. |
| PR [#320228](https://github.com/NixOS/nixpkgs/pull/320228) | — | The 24.11 rename PR. |
| Issue [#141803](https://github.com/NixOS/nixpkgs/issues/141803) | — | Tracking issue. |
| Issue [#232420](https://github.com/NixOS/nixpkgs/issues/232420) | — | `autoAddDriverRunpath` rename. |
| PR [#158079](https://github.com/NixOS/nixpkgs/pull/158079) | — | Initial `hardware.drivers` proposal (superseded). |
