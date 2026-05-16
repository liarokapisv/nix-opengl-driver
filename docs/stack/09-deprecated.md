# 09 — Deprecated / historical

Things contributors will see in old issues, PRs, blog posts, and
Stack Overflow answers — and shouldn't mistake for current
practice. Listed so that new recipe code doesn't accidentally
resurrect them.

## Legacy `hardware.opengl.*` option names

Replaced in NixOS 24.11 by `hardware.graphics.*`. The old names are
still accepted via `mkRenamedOptionModule` shims in
`nixos/modules/hardware/graphics.nix` but emit deprecation warnings
and may be removed in a future release. Full rename table:
[`08-nixos-options.md`](08-nixos-options.md) §"The 24.11 rename".

When you see `hardware.opengl.extraPackages = [ ... ]` in a 2023-era
NixOS config, mentally translate it to
`hardware.graphics.extraPackages = [ ... ]`.

## `hardware.opengl.driSupport`, `s3tcSupport`

Both removed in the 24.11 rename:
- **`driSupport`**: a leftover from the days when nixpkgs Mesa
  could be built without DRI. Mesa has been DRI-only since long
  before glvnd; the option was a no-op for years before its
  removal.
- **`s3tcSupport`**: S3TC (S3 Texture Compression) was patented;
  Mesa shipped both a "with S3TC" and "without" build. The patents
  expired in 2017; modern Mesa always includes S3TC. Option removed
  with no replacement.

If a 2018-era guide tells you to set either of these, ignore.

## AMDGPU-PRO

`hardware.opengl.extraPackages = [ amdgpu-pro ]` no longer works.
AMD's proprietary userspace was removed from nixpkgs years ago for
maintenance reasons — the upstream packaging was painful, the
license forbade Hydra building, and the open Mesa + RADV stack
caught up and surpassed it for non-workstation use.

Modern AMD = **Mesa**:
- GL: `radeonsi_dri.so` (Gallium) via `pkgs.mesa`.
- Vulkan: `libvulkan_radeon.so` (RADV) via `pkgs.mesa`.
- OpenCL: `libamdocl64.so` via `rocmPackages.clr.icd`.
- Optional alternative Vulkan: `amdvlk` (open-source, AMD-maintained).

If a user explicitly needs AMDGPU-PRO (the small subset of users
running workstation OpenCL / pro-grade apps that historically
depended on it), the right answer in 2026 is: ROCm OpenCL, plus
AMDVLK for Vulkan, plus Mesa radeonsi for GL. No AMDGPU-PRO needed.

## Bumblebee / Optimus-via-bbswitch

`hardware.bumblebee.enable = true` and `services.tlp` + bbswitch
PCI power-management hacks were the 2014-era answer to hybrid
NVIDIA laptops (the "Optimus" generation). All of this was
superseded by NVIDIA's own PRIME render-offload support, configured
under `hardware.nvidia.prime.{offload,sync,reverseSync}` on NixOS
24.11+.

The recipe never needs to think about bumblebee. If a contributor
proposes a `BumblebeeStrategy` enum variant, redirect them to
`hardware.nvidia.prime` and the `__GLX_VENDOR_LIBRARY_NAME=nvidia`
env-var pattern (which is per-application, not a farm-level
concern).

## Pre-glvnd `libGL.so`

Until ~2017, every distro had a single `libGL.so.1` that was
*either* Mesa's or NVIDIA's, with alternatives-style switching:

- Debian/Ubuntu: `update-alternatives --config libGL`
- Fedora: `libGL` slot in `alternatives`
- Arch: switch packages outright

Switching meant `ldconfig` reshuffling and broke if you had both
vendors installed. NixOS used a `linkFarm` hack to fake it. The
NVIDIA driver shipped a *full* `libGL.so.1` that replaced Mesa's
when active.

glvnd ended this. Today's `libGL.so.1` is a thin dispatcher
(provided by `libglvnd`) that loads vendor `libGLX_*.so` providers
discovered via filesystem manifests. Both Mesa's `libGLX_mesa.so.0`
and NVIDIA's `libGLX_nvidia.so.0` can coexist; the dispatcher picks
at runtime per-context. Same model for EGL.

Practical impact for this project: the recipe puts both `libglvnd`
(dispatcher) **and** the relevant vendor providers
(`libGLX_mesa.so.0`, `libGLX_nvidia.so.0`) into the farm. The pre-
glvnd "one-or-the-other" mental model is wrong.

Important context for reading old Stack Overflow answers: anything
about `update-alternatives libGL`, `glx-alternatives`, or "fix
NVIDIA breaking Mesa libGL" predates glvnd and is no longer
applicable.

## `mesa.drivers` output

In nixpkgs branches up to ~`release-23.11`, `pkgs.mesa` had a
separate `drivers` output containing the DRI and Vulkan ICDs, while
`pkgs.mesa` proper held only `libGLX_mesa.so.0` and friends. The
NixOS `hardware.opengl` module historically referenced `mesa.drivers`
in its default `package` value.

This was merged back into the main output in `nixos-24.05` because:
- Build-time path baking depends on knowing where the drivers will
  live; the split made path management harder.
- Almost every consumer pulled both outputs anyway, so the split
  was saving nothing.
- The `pkgs.mesa.drivers` reference still resolves to the main
  output via an alias, but emits a warning.

**Rule**: new recipe code references `pkgs.mesa`. Old recipe code
that references `pkgs.mesa.drivers` should be migrated when
touched.

## `rocm-opencl-icd` → `rocmPackages.clr.icd`

The old top-level `rocm-opencl-icd` attr was renamed and moved
under the `rocmPackages` scope. The new attr is `rocmPackages.clr.icd`
(reflecting upstream's rename from `ROCm-OpenCL-Runtime` to `clr`
— Common Language Runtime — which contains both OpenCL and HIP).

Functionality is identical; only the attr path changed. The recipe
uses `rocmPackages.clr.icd`.

## `vaapiVdpau` (now-overlapping with `libvdpau-va-gl`)

`vaapiVdpau` is the older nixpkgs name for what is essentially the
same `libvdpau-va-gl` shim. Current nixpkgs has both attrs with the
same upstream source; convention is to use `libvdpau-va-gl` going
forward. NixOS examples in older docs use `vaapiVdpau`; the recipe
should standardize on `libvdpau-va-gl`.

## `mesa_drivers`

A historical alias for `mesa.drivers`. Removed entirely. Don't use.

## `nvidia_x11.persistenced` / `.settings` (as farm contents)

These outputs of `nvidia_x11` are the `nvidia-persistenced` daemon
and the `nvidia-settings` GUI respectively. They are *userland
tools*, not driver libraries — they don't belong in
`/run/opengl-driver`. They are installed separately (typically
`environment.systemPackages`). Don't add them to the recipe's
`extraPackages` push.

## Direct `LD_LIBRARY_PATH` distribution wrappers

`nixGL` (`github.com/nix-community/nixGL`) is the historical
env-var-based approach to the same problem this tool solves: it
wraps each command with `LD_LIBRARY_PATH=...` pointing at a
nixpkgs-built Mesa+drivers tree. Reasons it doesn't replace
`nix-opengl-driver` are in [`../../DESIGN.md`](../../DESIGN.md)
§"nixGL" — the short version: env vars don't propagate cleanly
across child processes, and `LD_LIBRARY_PATH` is easy to set
too broadly and pull host libc into Nix processes.

The recipe **never** sets `LD_LIBRARY_PATH`, `LIBGL_DRIVERS_PATH`,
`LIBVA_DRIVERS_PATH`, `VDPAU_DRIVER_PATH`, `VK_ICD_FILENAMES`,
`__EGL_VENDOR_LIBRARY_FILENAMES`, `__GLX_VENDOR_LIBRARY_NAME`, or
`OCL_ICD_VENDORS`. Apps use their RUNPATH-baked
`/run/opengl-driver` path. Any PR that adds env-var wrapping to
the CLI, service files, or tests will be rejected
([`../../CONTRIBUTING.md`](../../CONTRIBUTING.md) §"What we will
not merge").
