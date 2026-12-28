# Digest host-variety-r2-3: contents of /run/opengl-driver and how nixpkgs loaders find it

Accessed: 2026-12-28 for every source. Web only; no local repository file was read.
"master" means the branch head on the access date (nixpkgs master then carried mesa 26.3.3 and mesa-libgbm 26.3.1). Raw files carry no publication date, so `pub_date` is "n/a (branch head)".
Confidence: high = read in raw primary source; medium = primary source read through a summarising fetch, or a maintainer's forum statement; low = inference from the retrieved evidence.

Short source keys used below:

- NP = `https://raw.githubusercontent.com/NixOS/nixpkgs/master/` (publisher NixOS/nixpkgs)
- VL = `https://raw.githubusercontent.com/KhronosGroup/Vulkan-Loader/main/` (publisher Khronos)
- MESA = `https://gitlab.freedesktop.org/mesa/mesa/-/raw/main/` (publisher Mesa project)
- GLVND = `https://gitlab.freedesktop.org/glvnd/libglvnd/-/raw/master/` (publisher libglvnd project)
- WSL = `https://raw.githubusercontent.com/nix-community/NixOS-WSL/main/modules/wsl-distro.nix` (publisher nix-community)
- NV = `https://download.nvidia.com/XFree86/Linux-x86_64/580.95.05/README/` (publisher NVIDIA, driver 580.95.05 README; page date not shown)

## (a) Findings

### 1. Loader search paths in nixpkgs

| # | Claim | Source | pub_date | Confidence | Class |
|---|---|---|---|---|---|
| F1 | nixpkgs `libglvnd` compiles in `DEFAULT_EGL_VENDOR_CONFIG_DIRS="/run/opengl-driver/share/glvnd/egl_vendor.d:/etc/glvnd/egl_vendor.d:/usr/share/glvnd/egl_vendor.d"`. The comment says "FHS paths are added so that non-NixOS applications can find vendor files." So libEGL from nixpkgs DOES read the host's EGL vendor JSONs. | NP `pkgs/by-name/li/libglvnd/package.nix` | n/a (branch head) | high | pattern |
| F2 | Only `libGLX.so` gets `addDriverRunpath` (RUNPATH `/run/opengl-driver/lib`). The comment: "libEGL does not need it because it uses driver config files which should contain absolute paths to libraries." | same file | n/a | high | pattern |
| F3 | libglvnd EGL loads the manifest's `library_path` three ways: absolute path is passed to `dlopen` as is; a bare soname is passed to `dlopen` as is ("no special handling needed"); a relative path is resolved against the JSON's directory. `__EGL_VENDOR_LIBRARY_FILENAMES` and `__EGL_VENDOR_LIBRARY_DIRS` override the compiled dirs. | GLVND `src/EGL/libeglvendor.c` | n/a | high | pattern |
| F4 | libglvnd GLX builds the name `libGLX_<vendor>.so.0` and calls `dlopen(filename, RTLD_LAZY)` with that bare name; the vendor comes from the X server or `__GLX_VENDOR_LIBRARY_NAME`. With F2, the farm must hold `lib/libGLX_mesa.so.0` and/or `lib/libGLX_nvidia.so.0` directly in `/run/opengl-driver/lib`. | GLVND `src/GLX/libglxmapping.c` | n/a | high | pattern |
| F5 | nixpkgs `vulkan-loader` sets only `-DSYSCONFDIR=/run/opengl-driver/share` on Linux. Upstream CMake: when SYSCONFDIR is given, "use it and do not force /etc" (no `EXTRASYSCONFDIR=/etc`), but `FALLBACK_CONFIG_DIRS="/etc/xdg"` and `FALLBACK_DATA_DIRS="/usr/local/share:/usr/share"` stay. So the loader reads `/run/opengl-driver/share/vulkan/{icd.d,implicit_layer.d,explicit_layer.d}`, NOT `/etc/vulkan/icd.d`, but DOES read host `/usr/share/vulkan/icd.d` and `/usr/local/share/vulkan/icd.d` (or whatever `$XDG_DATA_DIRS` lists), plus `$XDG_DATA_HOME` / `$XDG_CONFIG_HOME`. | NP `pkgs/by-name/vu/vulkan-loader/package.nix`; VL `CMakeLists.txt`; VL `docs/LoaderDriverInterface.md` | n/a | high | pattern |
| F6 | Vulkan manifest `library_path`: "If 'library_path' specifies a filename, the library must live in the system's shared object search path"; relative is relative to the JSON; the doc's own remedy for a bare name that is not found is `LD_LIBRARY_PATH`. So farm manifests must carry absolute paths. | VL `docs/LoaderDriverInterface.md` | n/a | high | pattern |
| F7 | nixpkgs `ocl-icd` (2.3.5) is configured with `--enable-custom-vendordir=/run/opengl-driver/etc/OpenCL/vendors`. Upstream help text: "use the given directory instead of /etc/OpenCL/vendors". So there is no compiled-in host fallback for OpenCL. | NP `pkgs/by-name/oc/ocl-icd/package.nix`; `https://raw.githubusercontent.com/OCL-dev/ocl-icd/master/configure.ac` (OCL-dev) | n/a | high | pattern |
| F8 | nixpkgs `libva` sets `-Ddriverdir=/run/opengl-driver/lib/dri:/usr/lib/dri:/usr/lib32/dri:/usr/lib/x86_64-linux-gnu/dri:/usr/lib/i386-linux-gnu/dri` ("Add FHS and Debian paths for non-NixOS applications"). So nixpkgs libva DOES fall back to host VA drivers by absolute directory. | NP `pkgs/development/libraries/libva/default.nix` | n/a | high | pattern |
| F9 | nixpkgs `libvdpau` sets `-Dmoduledir=/run/opengl-driver/lib/vdpau` only; no host path. | NP `pkgs/by-name/li/libvdpau/package.nix` | n/a | high | pattern |
| F10 | nixpkgs `libgbm` is its own derivation (`mesa-libgbm`, `pkgs/development/libraries/mesa/gbm.nix`), versioned apart from mesa "because libgbm is a world rebuild", with `gbm-backends-path=/run/opengl-driver/lib/gbm`. Main mesa is built with `libgbm-external=true`. | NP `pkgs/development/libraries/mesa/gbm.nix`, `.../mesa/default.nix` | n/a | high | version-compat |
| F11 | Mesa libgbm backend lookup: `GBM_BACKEND` env first, then the DRM driver name from `drmGetVersion` (so `nvidia-drm` gives `nvidia-drm_gbm.so`), then `dri` (`dri_gbm.so`). Search path is `GBM_BACKENDS_PATH` (non-setuid only) or else the compiled default; files are opened as `<dir>/<name>_gbm.so`. So the farm needs `lib/gbm/dri_gbm.so` (Mesa) and, with NVIDIA, `lib/gbm/nvidia-drm_gbm.so`. | MESA `src/gbm/main/backend.c`, `src/loader/loader.c` | n/a | high | pattern |
| F12 | nixpkgs mesa rewrites its manifests to absolute store paths: EGL vendor JSON (`"libEGL_` to `$out/lib/libEGL_`), Vulkan implicit/explicit layer JSONs (`libVkLayer_`), and writes `rusticl.icd` with an absolute path in the `opencl` output. This also shows that upstream manifests name the library by bare soname. | NP `pkgs/development/libraries/mesa/default.nix` | n/a | high | pattern |
| F13 | On NixOS, `/run/opengl-driver` is a tmpfiles `L+` link to `buildEnv { paths = [ cfg.package ] ++ cfg.extraPackages; }`, with `hardware.graphics.package` defaulting to `pkgs.mesa`; `/run/opengl-driver-32` likewise. | NP `nixos/modules/hardware/graphics.nix` | n/a | high | pattern |
| F14 | Consequence of F1+F3 (inference, not a retrieved report): a host manifest with a bare soname (`libEGL_mesa.so.0`) is handed to `dlopen` from the Nix libEGL, which has no driver RUNPATH (F2); it will resolve only if something else puts the lib on the search path. A host manifest or host VA driver dir with an absolute host path (F8, and `/usr/share/vulkan/icd.d` in F5) lets a nixpkgs process load a host-built library. A farm does not turn these fallbacks off; it only wins by being listed first. | derived from F1, F2, F3, F5, F8 | n/a | low | failure-report |
| F15 | The nixpkgs manual still recommends, for non-NixOS, launching with nixpkgs `libglvnd` and `mesa` in `LD_LIBRARY_PATH`. It documents no env-free route. | NP `doc/packages/opengl.section.md` | n/a | high | landscape |

### 2. Hybrid GPU file set

| # | Claim | Source | pub_date | Confidence | Class |
|---|---|---|---|---|---|
| F16 | nixpkgs `nvidia-x11` builder installs, with absolute store paths: `etc/OpenCL/vendors/nvidia.icd`; `share/vulkan/icd.d/nvidia_icd.json` (pointing at `lib/libGLX_nvidia.so`); `share/vulkan/implicit_layer.d/nvidia_layers.json`; `share/glvnd/egl_vendor.d/10_nvidia.json` (`library_path` prefixed with `$i/lib/`); and, when `15_nvidia_gbm.json` exists, `lib/gbm/nvidia-drm_gbm.so` as a symlink to `libnvidia-allocator.so`. | NP `pkgs/os-specific/linux/nvidia-x11/builder.sh` | n/a | high | pattern |
| F17 | NixOS NVIDIA module puts into `hardware.graphics.extraPackages`: `nvidia_x11.out` plus a `symlinkJoin` of EGL external platform packages: `egl-wayland`; `egl-gbm` (driver >= 495); `egl-wayland2` and `egl-x11` (driver >= 560). For drivers older than 595 it renumbers the JSON priorities (`99 - NN`) to fix "reversed priorities". | NP `nixos/modules/hardware/video/nvidia.nix` | n/a | high | version-compat |
| F18 | The external platform JSONs are NOT found through `/run/opengl-driver` by the driver itself: NixOS adds `environment.etc."egl/egl_external_platform.d".source = "/run/opengl-driver/share/egl/egl_external_platform.d/"`. A farm on a non-NixOS host therefore needs `/etc/egl/egl_external_platform.d` (or the host's own `/usr/share/egl/egl_external_platform.d`) for these, which is outside the farm directory. | same file | n/a | high | pattern |
| F19 | NVIDIA's own layout: `/usr/share/egl/egl_external_platform.d/10_nvidia_wayland.json` (libnvidia-egl-wayland.so.1), `15_nvidia_gbm.json` (libnvidia-egl-gbm.so.1), `/etc/vulkan/icd.d/nvidia_icd.json`, `/etc/vulkan/implicit_layer.d/nvidia_layers.json`, `libGLX_nvidia.so.0` and `libEGL_nvidia.so.0` (both usable as Vulkan ICDs). GBM backend needs `libgbm.so.1` from Mesa >= 21.2. | NV `installedcomponents.html`, `gbm.html` | not shown | high | landscape |
| F20 | `nvidia-offload` on NixOS is env vars only: `__NV_PRIME_RENDER_OFFLOAD=1`, `__NV_PRIME_RENDER_OFFLOAD_PROVIDER=NVIDIA-G0`, `__GLX_VENDOR_LIBRARY_NAME=nvidia`, `__VK_LAYER_NV_optimus=NVIDIA_only`. NVIDIA README agrees: offload is selected by `__NV_PRIME_RENDER_OFFLOAD`; GLX additionally needs `__GLX_VENDOR_LIBRARY_NAME=nvidia`; `__NV_PRIME_RENDER_OFFLOAD` is what causes `VK_LAYER_NV_optimus` to load. So on a hybrid laptop the file set is the union of Mesa and NVIDIA files in one farm, and per-app GPU choice is an env-var decision made by the user, not by the farm. | NP `nixos/modules/hardware/video/nvidia.nix`; NV `primerenderoffload.html` | not shown | high | pattern |

Union file set for a Mesa + NVIDIA farm that follows from F4, F5, F7, F9, F11, F12, F16, F17:
`lib/libGLX_mesa.so.0`, `lib/libGLX_nvidia.so.0`, `share/glvnd/egl_vendor.d/{10_nvidia,50_mesa}.json`, `share/vulkan/icd.d/*.json`, `share/vulkan/implicit_layer.d/{nvidia_layers.json, Mesa layer JSONs}`, `etc/OpenCL/vendors/*.icd`, `lib/gbm/{dri_gbm.so,nvidia-drm_gbm.so}`, `lib/vdpau/`, `lib/dri/` (VA drivers), `share/egl/egl_external_platform.d/*.json` (plus the `/etc/egl` link of F18). The name `50_mesa.json` and the Mesa device-select layer file name were not read in a primary file this run.

### 3. WSL2

| # | Claim | Source | pub_date | Confidence | Class |
|---|---|---|---|---|---|
| F21 | Mesa d3d12 opens D3D12 with `util_dl_open(UTIL_DL_PREFIX "d3d12" UTIL_DL_EXT)` and DXCore with `util_dl_open(UTIL_DL_PREFIX "dxcore" UTIL_DL_EXT)`; `util_dl_open` is `dlopen(filename, RTLD_NOW | RTLD_LOCAL)`. So both are opened by bare name, no path. | MESA `src/gallium/drivers/d3d12/d3d12_screen.cpp`, `d3d12_dxcore_screen.cpp`, `src/util/u_dl.c` | n/a | high | pattern |
| F22 | nixpkgs mesa builds `d3d12` ("WSL emulated GPU") and `microsoft-experimental` (dzn) by default, and its only RPATH addition on `libgallium*.so` is `${vulkan-loader}/lib` ("so Zink can find libvulkan.so"). Nothing adds `/usr/lib/wsl/lib` or `/run/opengl-driver/lib`. | NP `pkgs/development/libraries/mesa/default.nix` | n/a | high | pattern |
| F23 | NixOS-WSL `wsl.useWindowsDriver` builds a `wsl-lib` package of symlinks to a fixed list under `/usr/lib/wsl/lib` (`libd3d12.so`, `libd3d12core.so`, `libdxcore.so`, CUDA and nv* libs, `nvidia-smi`; extendable with `wsl.wslLibExtraLinks`) and adds it to `hardware.graphics.extraPackages`. So yes, the files land in `/run/opengl-driver/lib`. The module sets no `LD_LIBRARY_PATH`. | WSL | n/a | high | pattern |
| F24 | NixOS-WSL issue #454 "Hardware acceleration does not work without LD_LIBRARY_PATH hacks": open, opened 2024-04-16, last comment 2026-08-12. Despite F23, users still report needing `LD_LIBRARY_PATH=/run/opengl-driver/lib` (often with `GALLIUM_DRIVER=d3d12` and `MESA_D3D12_DEFAULT_ADAPTER_NAME`); Intel/AMD paths additionally needed extra host-style libs (`libedit.so.2`, `libssl.so.3`). A maintainer called `LD_LIBRARY_PATH` "a big foot gun" and declined to set it by default. No nixpkgs PR is linked in the thread. | `https://github.com/nix-community/NixOS-WSL/issues/454` (nix-community) | opened 2024-04-16, updated 2026-08-12 | medium (read through a summarising fetch) | failure-report |
| F25 | Env-free route: none evidenced as shipped anywhere. From F21 + F22, the missing piece is a RUNPATH on the object that calls `dlopen` (libgallium, and the dzn ICD), since files in `/run/opengl-driver/lib` alone are not found (F24). A farm tool that builds its own Mesa could add `/run/opengl-driver/lib` to that RUNPATH; this is a design inference, untested, and the D3D12 libs' own dependencies (F24: libedit, libssl) would still have to resolve. | derived from F21, F22, F24 | n/a | low | pattern |

### 4. GBM / Mesa version skew

| # | Claim | Source | pub_date | Confidence | Class |
|---|---|---|---|---|---|
| F26 | Failure seen in 2025: `MESA-LOADER: failed to open dri: /run/opengl-driver/lib/gbm/dri_gbm.so ... (search paths /run/opengl-driver/lib/gbm, suffix _gbm)` when an app from nixos-unstable ran on a NixOS 24.11 system; a second user had the same from a dev shell on nixpkgs master and fixed it by pinning to 24.11. | `https://discourse.nixos.org/t/mesa-loader-failed-to-find-dri-gdm-so/61015` (NixOS Discourse) | 2025-03-01 to 2025-03-13 | high | failure-report |
| F27 | Maintainer-level explanation (ElvishJerricco): mixing libgbm and driver Mesa versions was always unsafe. Mesa 24.3 was "intended to be the last such breaking change": any system on mesa >= 24.3 works with any app whose libgbm is >= 24.3, but apps with libgbm < 24.3 do not work with drivers >= 24.3 "and vice versa". | same thread | 2025-03-01 | medium | version-compat |
| F28 | Same author, later: app-side libgbm "now is only a stub that dynamically links in the libgbm from the host system"; packages built from nixpkgs revisions with the change "will work on any host system built with a revision of nixpkgs that has those changes, even if those two versions of nixpkgs have different mesa versions". Advice from another user in the thread: "Don't mix channels". | `https://discourse.nixos.org/t/updating-to-mesa-25-0-2/62563` (NixOS Discourse) | 2025-04-02 | medium | version-compat |
| F29 | Farm-revision guidance: no official statement found. What the evidence supports: build the farm from a nixpkgs revision with mesa >= 24.3 and expect apps from 24.11 or older (libgbm < 24.3) to fail GBM against it (F27). A separate glibc skew remains: a 2024 thread describes `GLIBC_2.34 not found` when driver libs from a newer nixpkgs are loaded into an app from an older one. | F27, F28; `https://discourse.nixos.org/t/help-understanding-the-libgl-abi-problem-and-possible-solutions/42022` (NixOS Discourse) | 2024-03-22 | low (inference for the guidance; medium for the glibc report) | version-compat |

## (b) Leads (not followed, budget)

- nixpkgs issue #62169 "Support libGL in non-NixOS Nixpkgs" (named in the 42022 thread); status not checked.
- Mesa issue 13318 (cited in NixOS-WSL #454 for integrated-GPU trouble with d3d12); not opened.
- Whether libglvnd de-duplicates same-named vendor JSONs across dirs (farm `50_mesa.json` vs host `/usr/share/glvnd/egl_vendor.d/50_mesa.json`): read the rest of `libeglvendor.c`.
- Where NVIDIA's `libEGL_nvidia` looks for `egl_external_platform.d` and its env override; `NVIDIA/eglexternalplatform` README only says the loader is JSON-based like GLVND.
- nixpkgs `FALLBACK_VENDOR_NAME` for libglvnd GLX (upstream default is `indirect`); matters for X servers that do not announce a vendor.
- Mesa device-select layer manifest name and Mesa's DRI driver lookup in 26.x (no `dri-drivers-path` flag is set in nixpkgs mesa; not traced further).
- `ocl-icd` runtime env overrides (`OCL_ICD_VENDORS`) and whether nixpkgs ships `opencl-icd-loader` under another path.
- glibc `dlopen` bare-name resolution rules (caller RUNPATH vs ld.so cache) were not retrieved; F14 and F25 rest on them.
- Wiki page `https://wiki.nixos.org/wiki/Nixpkgs_with_OpenGL_on_non-NixOS` lists nixGL, nix-gl-host, nix-system-graphics; seen only in search results.

## (c) Not found

- Any issue reporting a nixpkgs app on Ubuntu/Fedora that loaded the host's `libEGL_mesa`/`libGLX_mesa` or a host Vulkan ICD through the FHS fallbacks and crashed. Two searches returned only general threads.
- Any nixpkgs PR or option that adds `/usr/lib/wsl/lib` to a RUNPATH, or a `wsl` switch in nixpkgs mesa.
- `pkgs/by-name/op/opencl-icd-loader/package.nix`, `pkgs/by-name/li/libgbm/package.nix`, `pkgs/by-name/li/libva/package.nix` (HTTP 404 at those paths; libva and libgbm live under `pkgs/development/libraries/`).
- Any 2026 report of GBM skew breakage, or official guidance on which nixpkgs revision a non-NixOS farm should track.
- Publication date of the NVIDIA 580.95.05 README pages.
