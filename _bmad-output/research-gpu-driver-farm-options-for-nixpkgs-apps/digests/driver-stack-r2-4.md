# Digest driver-stack-r2-4: NVIDIA proprietary userspace for nixpkgs apps on non-NixOS hosts

Decision served: should a driver-farm tool make (A) a matching-version nixpkgs build (`mkDriver` + `libsOnly`) or (B) reuse of the host's installed NVIDIA libraries its primary path in late 2026.

All sources accessed 2026-12-28. Page contents were read through a fetch tool that summarises; quotes are short and were returned by that tool. 12 distinct sources, 19 tool calls.

Source keys

- S1 NVIDIA README 620.85.02, Installed Components: https://download.nvidia.com/XFree86/Linux-x86_64/620.85.02/README/installedcomponents.html (NVIDIA; no page date, version 620.85.02)
- S2 NVIDIA README 570.211.01, Installed Components: https://download.nvidia.com/XFree86/Linux-x86_64/570.211.01/README/installedcomponents.html (NVIDIA; no page date)
- S3 NVIDIA README 620.85.02, Minimum Requirements: https://download.nvidia.com/XFree86/Linux-x86_64/620.85.02/README/minimumrequirements.html (NVIDIA; no page date)
- S4 nixpkgs master `generic.nix`: https://raw.githubusercontent.com/NixOS/nixpkgs/master/pkgs/os-specific/linux/nvidia-x11/generic.nix (NixOS/nixpkgs; master as of access)
- S5 nixpkgs master `builder.sh`: https://raw.githubusercontent.com/NixOS/nixpkgs/master/pkgs/os-specific/linux/nvidia-x11/builder.sh (NixOS/nixpkgs; master as of access)
- S6 nixpkgs master `default.nix`: https://raw.githubusercontent.com/NixOS/nixpkgs/master/pkgs/os-specific/linux/nvidia-x11/default.nix (NixOS/nixpkgs; master as of access)
- S7 nixpkgs commit 78f6ee7b "nixos/nvidia: utilize ICD libraries built from source" (mirror): https://code.ornl.gov/nix/nixpkgs/-/commit/78f6ee7ba2ff786906dc3525a97f52c5912cc042 (author ccicnce113424; 2026-03-11)
- S8 nix-gl-host README and INTERNALS: https://raw.githubusercontent.com/numtide/nix-gl-host/main/README.md and https://raw.githubusercontent.com/numtide/nix-gl-host/main/INTERNALS.md (numtide; main as of access)
- S9 nix-gl-host issue list and issue #9: https://github.com/numtide/nix-gl-host/issues and https://github.com/numtide/nix-gl-host/issues/9 (numtide; latest issue 2025-08-01; #9 opened 2023-12-19)
- S10 NixOS Discourse "NVidia build dependency errors using nvidiaPackages.mkDriver": https://discourse.nixos.org/t/nvidia-build-dependency-errors-using-nvidiapackages-mkdriver/75009 (community; 2026-02-04 to 2026-02-07)
- S11 NixOS wiki "Nixpkgs with OpenGL on non-NixOS": https://wiki.nixos.org/wiki/Nixpkgs_with_OpenGL_on_non-NixOS (community wiki; last edited 2026-06-03)
- S12 NVIDIA Developer Forum, JetPack glibc thread: https://forums.developer.nvidia.com/t/jetpack-6-2-host-with-jetpack-5-2-container-glibc-incompatibility-at-runtime/337140 (NVIDIA forum, staff reply; 2025-06-25 to 2025-06-30)

## (a) Findings

### 1. Driver file set, 620.85.02 vs 570.211.01

F1. The 620.85.02 README lists, for the graphics path: `libEGL.so.1`, `libGLESv1_CM`, `libGLESv2`, `libGLX_nvidia.so.0`, `libEGL_nvidia.so.0`, GLVND client libs (`libOpenGL.so.0`, `libGLX.so.0`, `libGLdispatch.so.0`, `libGL.so.1`), `libnvidia-egl-wayland.so.1` with `/usr/share/egl/egl_external_platform.d/10_nvidia_wayland.json`, `libnvidia-egl-gbm.so.1` with `/usr/share/egl/egl_external_platform.d/15_nvidia_gbm.json`, and the internal libs `libnvidia-cfg`, `-eglcore`, `-glcore`, `-glsi`, `-glvkspirv`, `-gpucomp`, `-rtcore`, `-allocator`, `-tls`, `-present`, all suffixed `.so.620.85.02`.
Source S1. Publisher NVIDIA. Confidence high. Class version-compat.

F2. Vulkan config paths in 620.85.02: `/etc/vulkan/icd.d/nvidia_icd.json`, `/etc/vulkan/implicit_layer.d/nvidia_layers.json`; VulkanSC: `/usr/lib/libnvidia-vksc-core.so.1` with `/etc/vulkansc/icd.d/nvidia_icd.json` (x86_64 only) and `/usr/bin/nvidia-pcc`. Same paths in 570.211.01, where the Vulkan ICD JSON references `libGLX_nvidia.so.0`.
Sources S1, S2. Confidence high. Class version-compat.

F3. Other libs in both branches: `/usr/lib/vdpau/libvdpau_nvidia.so.<ver>`, `libnvidia-pkcs11.so.<ver>` and `libnvidia-pkcs11.openssl3.so.<ver>` (Confidential Compute; 570 page says the openssl3 one falls back to 1.1), CUDA/OpenCL/NVENC/NvFBC/OptiX/NGX set, `libnvidia-ml`, `libnvidia-gtk2/3`.
Sources S1, S2. Confidence high. Class version-compat.

F4. Diff 570.211.01 to 620.85.02 as documented: added `libnvidia-present.so.<ver>` ("NvPresent ... containing a Vulkan layer implementing NVIDIA Smooth Motion"), `/usr/bin/nvidia-powerd`, `libnvcuextend` (aarch64 only), and X.Org 26.1 in the supported list. `libnvidia-gpucomp` is in both. No library listed for 570 is absent from 620 in the fetched lists.
Sources S1, S2, S3. Confidence medium (two summarised page reads; no byte diff). Class version-compat.

F5. Neither README page mentions `libnvidia-egl-xcb`, `libnvidia-egl-xlib`, `egl-wayland2`, `nvidia-drm_gbm.so`, `libnvidia-wayland-client`, a `libnvidia-sandboxutils` library, or the EGL vendor JSON (`10_nvidia.json` / `glvnd/egl_vendor.d`). A second literal string search of the 620 page returned NOT FOUND for "xlib", "wayland2", "nvidia-drm_gbm", "wayland-client", "egl_vendor", "20_nvidia_xcb", "20_nvidia_xlib", "99_nvidia_wayland2"; "xcb" occurs only in an `ldd` example line.
Sources S1 (two reads), S2. Confidence high that the README omits them; this does NOT show the files are absent from the `.run` (see F6). Class version-compat.

F6. The README is an incomplete file inventory. nixpkgs `builder.sh` removes `libnvidia-egl-*`, `libnvidia-wayland-client*` and `libnvidia-gtk*` from the unpacked `.run` ("built from source"), processes `10_nvidia.json` into `share/glvnd/egl_vendor.d`, and creates `lib/gbm/nvidia-drm_gbm.so` as a symlink to `libnvidia-allocator.so`. The NixOS module adds source-built `egl-wayland2` and `egl-x11` for drivers 560 and newer. So those files exist in or around the driver package although the README omits them.
Sources S5, S7. Confidence high for nixpkgs behaviour; medium for the exact `.run` contents (inferred from the removal globs). Class version-compat.

F7. Both branches ship `/usr/share/nvidia/files.d/sandboxutils-filelist.json`, described as listing "all the driver files" for container runtimes (the 620 page names nvidia-container-toolkit and enroot). No `libnvidia-sandboxutils` library is documented.
Sources S1, S2. Confidence high. Class pattern. Relevance to B: NVIDIA itself publishes a machine-readable per-version list of host files to reuse.

### 2. nixpkgs `mkDriver` (approach A)

F8. `mkDriver = generic;` in `default.nix`, i.e. it is `generic.nix` with a 32-bit `lib32` build attached. Arbitrary versions can be built by passing `version` and hashes.
Source S6. Confidence high. Class landscape.

F9. Current outer arguments of `generic.nix`: `version` (required), `url ? null`, `sha256_32bit ? null`, `sha256_64bit` (required), `sha256_aarch64 ? null`, `openSha256 ? null`, `settingsSha256 ? null`, `settingsVersion`, `persistencedSha256 ? null`, `persistencedVersion`, `fabricmanagerSha256`, `fabricmanagerVersion`, `useGLVND ? true`, `useProfiles ? true`, `preferGtk2`, `settings32Bit`, `useSettings ? true`, `usePersistenced ? true`, `useFabricmanager ? false`, `ibtSupport`, patch and hook arguments, `broken`, `brokenOpen`. Inner arguments include `libsOnly ? false`, `disable32Bit`, `lib32`, `firmware`, `acceptLicense ? config.nvidia.acceptLicense or false`.
Source S4. Confidence high. Class version-compat.

F10. `libsOnly` still exists on master. It sets `patches = null`, drops the `bin`, `modsrc` and `firmware` outputs (leaving `out` plus `lib32` when 32-bit is bundled), sets `outputDev = null`, and makes `passthru.mod` empty. `builder.sh` has no `libsOnly` branch. The fetch found no `kernel` argument in the current file, while a search snippet of an older copy showed `assert !libsOnly -> kernel != null`; the file changed at some point.
Sources S4, S5. Confidence high for existence, medium for the full effect list. Class version-compat.

F11. Mandatory hashes: only `sha256_64bit` is unconditionally required on x86_64. Asserts require `settingsSha256` when `useSettings` (default true) and `persistencedSha256` when `usePersistenced` (default true); `openSha256` is optional. A libs-only caller therefore needs one hash if it passes `useSettings = false; usePersistenced = false;`. aarch64 needs `sha256_aarch64`. If `acceptLicense` is false and `openSha256` is null, `src` throws a licence-acceptance error.
Source S4; corroborated by S10 ("Only `sha256_64bit` and `openSha256` are needed on x86 if persistenced is disabled"). Confidence high. Class version-compat.

F12. Source URL: `https://us.download.nvidia.com/XFree86/Linux-x86_64/${version}/NVIDIA-Linux-x86_64-${version}.run` with a `download.nvidia.com` fallback; an explicit `url` overrides it. nixpkgs itself needs `url` overrides for `vulkan_beta` (621.73.07, NVIDIA Vulkan beta download) and for all datacenter builds `dc_570` (570.172.08), `dc_580` (580.196.07), `dc_590` (590.48.01), which use a Tesla path. So versions outside the XFree86 tree are not reachable by version string alone.
Sources S4, S6. Confidence high. Class version-compat.

F13. Versions pinned on master at access: production 620.85.02, new_feature 615.78.08, beta 595.45.04, vulkan_beta 621.73.07, legacy_580 580.196.11, legacy_535 535.288.01, legacy_470 470.256.02, legacy_390 390.157, legacy_340 340.108. Only these come with hashes; any other host version needs user-supplied hashes.
Source S6. Confidence high (volatile; master moves). Class version-compat.

F14. What the nixpkgs build drops from the `.run`: `libglx`/`libnvidia-wfb`, `libnvidia-gtk*`, `libnvidia-wayland-client*`, `libnvidia-egl-*`, the bundled GLVND libs (`libGL`, `libGLX`, `libEGL`, `libGLESv1_CM`, `libGLESv2`, `libOpenGL`, `libGLdispatch`, when `useGLVND`), `libOpenCL.so*`, and `libnvidia-pkcs11.so*`. `libvdpau*` is moved to `lib/vdpau`. JSONs are rewritten to absolute store paths: `share/vulkan/icd.d/nvidia_icd.json`, `share/vulkan/implicit_layer.d/nvidia_layers.json`, `etc/OpenCL/vendors/nvidia.icd`, `share/glvnd/egl_vendor.d/10_nvidia.json`. Every lib gets `patchelf --set-rpath "$out/lib:$libPath"`.
Source S5. Confidence high. Class pattern.

F15. Since 2026-03-11 the nixpkgs package output no longer contains the EGL external platform libraries or their JSONs. They come from separate source-built packages (`egl-wayland` always, `egl-gbm` for 495+, `egl-wayland2` and `egl-x11` for 560+) that the NixOS module merges via `symlinkJoin`; for drivers older than 595 the module renumbers the JSON priority prefixes (N to 99 minus N). A non-NixOS farm using `mkDriver` output alone gets no Wayland/GBM/X11 EGL platform and must replicate this module logic itself.
Source S7; consistent with S5. Confidence high. Class version-compat. This is the strongest new cost found for approach A.

### 3. Safety of approach B

F16. NVIDIA states the minimum glibc for 620.85.02 as 2.27, plus libvdpau 0.2, libvulkan 1.0.61, libcrypto (OpenSSL) "1.1.1, 3.0 and newer" (only for Confidential Compute), Wayland "1.20.0 and newer" (only on Wayland desktops), kernel 4.15+. The page says nothing about libstdc++ and nothing about a maximum glibc.
Source S3. Confidence high. Class version-compat. Inference (not a quoted claim): a driver built against glibc 2.27 symbols loaded into a nixpkgs process with a newer glibc is the supported direction of glibc compatibility; no source retrieved states this for the NVIDIA libs specifically.

F17. The driver userspace has runtime dependencies on non-NVIDIA host libraries: the 620 README's `ldd` example resolves `libxcb.so.1` from `/usr/lib/x86_64-linux-gnu/`, and nixpkgs sets an explicit `$libPath` RPATH on every driver lib. Which libs appear in that `libPath` was not retrieved.
Sources S1, S5. Confidence medium. Class version-compat.

F18. nix-gl-host (approach B reference): scans the host for drivers, copies the relevant DSOs into a cache under `XDG_CACHE_HOME` (`~/.cache/nix-gl-host/<sha256 of host dir>/{lib,glx,egl,cuda}`), rewrites the RUNPATH of the copies so `glx`, `egl`, `cuda` point at `../lib`, generates EGL JSON files, and injects only the top-level dirs into `LD_LIBRARY_PATH`. The host files are not modified. It states it avoids putting all dependencies on `LD_LIBRARY_PATH` because of ABI incompatibility risk.
Source S8. Confidence high. Class pattern.

F19. nix-gl-host's own risk statements: NixGL (approach A style) is "a safer approach as you're less likely to stumble upon any DSO ABI incompatibility"; DSO load order is "somewhat unpredictable ... first-come-first-served"; isolating with dlmopen/libcapsule is "far from trivial"; the author reports no ABI incompatibilities so far and that NVIDIA driver dependencies seem ABI-stable. Its `-p` LD_LIBRARY_PATH mode is labelled "DISCOURAGED" and "a major footgun".
Source S8. Confidence high. Class pattern.

F20. nix-gl-host health: self-declared "Current status: alpha"; proprietary NVIDIA only (GLX, EGL, CUDA; no OpenCL, no Mesa); tested on Ubuntu 20.04 and 22.04 only; "we won't accept new driver contributions at this time". Nine open issues; newest is #36 "Support Ubuntu 24.04 LTS" (2025-08-01); #7 "What's the status of the project?" (2023-08-24) and #12 "The possibility of moving to nix-community" (2023-12-21) are open. No open issue title mentions newer driver branches, Wayland, Vulkan or GLIBC errors.
Sources S8, S9. Confidence high for the facts; the absence of breakage reports may reflect low activity. Class ecosystem-health.

F21. nix-gl-host issue #9 (SomeoneSerge, 2023-12-19, open, no maintainer reply): host-copied libs resolve `libc.so.6` and `libstdc++.so.6` from the host multiarch dir; if host libs load first, "programs from Nixpkgs are going to start failing with missing (versioned) symbols". Reported for Jetson `cuda_compat`, called "an edge case". Proposed fix: link the copies against nixpkgs' glibc and libstdc++.
Source S9. Confidence high. Class failure-report. This is the libc-ABI failure mode of approach B stated by a nixpkgs CUDA maintainer, and the proposed fix (RUNPATH to nixpkgs libc) is the mitigation.

F22. NVIDIA staff on host-mounted driver libraries with a different-glibc userland (Jetson, 2025-06-26): container with glibc 2.31 on a host with glibc 2.35 failed in NVIDIA libs; reply "This is not supported", "Some hardware-related driver is mounted from the host directly". Matching host and container fixed it. This is the opposite direction from the nixpkgs case (consumer glibc older than host libs) and is Jetson-specific; the thread quotes no `GLIBC_x.y not found` line.
Source S12. Confidence medium. Class failure-report.

### 4. Approach A failing in practice

F23. NixOS wiki comparison (edited 2026-06-03): for proprietary NVIDIA, NixGL and nix-gl-host are marked supported; nix-system-graphics is marked with a warning, "Must be manually set to match OS driver version". nix-gl-host has no Mesa/AMD/Intel support.
Source S11. Confidence high. Class landscape.

F24. Hash burden for an unpackaged version (590.48.01, Feb 2026): a user calling `mkDriver` with five hashes got `Neither GTK2 nor GTK3 build dependencies found`; diagnosis was a wrong hash selecting the wrong source ("you might accidentally be using the nvidia-settings hash for the module"); fix was to drop unneeded hashes and use `lib.fakeHash` iteratively. NixOS context, not libs-only.
Source S10. Confidence high. Class failure-report.

F25. "Driver/library version mismatch" between Nix-provided userspace and the loaded kernel module is a known nixpkgs failure, tracked in NixOS/nixpkgs#255070 (reported open). Seen only in search-result text; the issue was not fetched.
Source: search result snippet for https://github.com/NixOS/nixpkgs/issues/255070. Confidence low. Class failure-report.

### Reading for the A vs B decision

- A's fetch path is brittle for exactly the hosts a generic tool meets: datacenter and Vulkan-beta versions need URL overrides (F12), any version not pinned in nixpkgs needs a user hash (F11, F13, F24), and since March 2026 `mkDriver` output lacks the EGL external platforms, so a farm must add and version-gate four extra source-built packages (F15).
- B's file inventory is now supported by NVIDIA through `sandboxutils-filelist.json` (F7), and NVIDIA documents a low glibc floor of 2.27 (F16). Its real risk is host libc/libstdc++ and other host deps being pulled into the nixpkgs process (F19, F21), which is addressed by RUNPATH-patching copies to nixpkgs libs rather than by `LD_LIBRARY_PATH`.
- The reference implementation of B is alpha and quiet (F20), so B means owning that logic rather than depending on nix-gl-host.

## (b) Leads

- Read `sandboxutils-filelist.json` from an unpacked 620.85.02 `.run` to get the authoritative per-version file list (covers the README gaps in F5), and check whether nvidia-container-toolkit already consumes it.
- nixpkgs PR 497342 (referenced by S7) for the pre-595 EGL external platform priority bug and the exact JSON numbering (`20_nvidia_xcb`, `20_nvidia_xlib`, `99_nvidia_wayland2`).
- The `libPath` definition in `generic.nix` to enumerate which nixpkgs libs the driver is RPATH-linked to (libdrm, libgbm, wayland, X11, xcb, stdenv.cc.cc.lib, openssl).
- NixOS/nixpkgs#255070 body for the mismatch-until-reboot failure mode.
- NVIDIA README chapter 40 (GBM) and the Wayland chapter for the documented GBM backend path.
- nix-gl-host `src/nixglhost.py` for the exact DSO name patterns it copies (not in README or INTERNALS).
- nvidia-container-toolkit release notes 1.17.6 (matching graphics libs against the exact driver version) and 1.18.x/1.19.x, surfaced in search but not fetched.
- Flatpak `org.freedesktop.Platform.GL.nvidia` extension as a third model (download matching `.run` at install time): not researched this run.

## (c) Not found

- Any NVIDIA statement about loading the userspace driver into a process with a different or newer glibc, or any maximum glibc. Only the 2.27 minimum was found.
- Any NVIDIA, libnvidia-container or nvidia-container-toolkit document giving a glibc floor for injected libraries.
- Any libstdc++ requirement in the NVIDIA README.
- README documentation of `libnvidia-egl-xcb`, `libnvidia-egl-xlib`, `egl-wayland2`, `nvidia-drm_gbm.so`, `libnvidia-wayland-client`, or the EGL vendor JSON path, in either 620.85.02 or 570.211.01.
- 2025-2026 nixpkgs issues about `mkDriver` failing specifically for the 600/610/620 branches; only the 590.48.01 hash thread was found.
- nix-gl-host issues about breakage with newer drivers; none by title.
- The list of host libraries nix-gl-host copies, and any mention of patchelf by name in its docs.
- Reports of download.nvidia.com URL layout changes; reports about distro-patched or vGPU driver versions; Flatpak statements.
- Whether `libsOnly = true` still evaluates cleanly on master with only `sha256_64bit` set (not tested, no source states it).
