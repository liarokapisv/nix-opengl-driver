# Digest: host variety (r1-5)

Accessed: 2026-12-28. Budget spent: 18 research tool calls, 8 pages fetched and read, 9 searches. Questions 1, 2 and 6 were prioritised; 3 is partly covered; 4 and 5 are thin.

Evidence grades used below:

- **read** = I fetched the page and the claim comes from its text.
- **snippet** = the claim comes only from a search-result summary; the page itself was not opened. Treat as a lead until re-read.

## (a) Findings

### Q1. Hybrid GPUs

| # | Claim | Source URL | Publisher | pub_date / last-updated | Accessed | Confidence | Class |
|---|---|---|---|---|---|---|---|
| 1.1 | NVIDIA PRIME render offload is opt-in per process: `__NV_PRIME_RENDER_OFFLOAD=1`. For GLX the app must also set `__GLX_VENDOR_LIBRARY_NAME=nvidia` "so that GLVND loads the NVIDIA GLX driver". For Vulkan or EGL, the README says the first variable "should be all that is needed". (read) | https://download.nvidia.com/XFree86/Linux-x86_64/580.95.05/README/primerenderoffload.html | NVIDIA (driver README, 580.95.05) | Driver 580.95.05; page carries no date | 2026-12-28 | high | pattern |
| 1.2 | For Vulkan, `__NV_PRIME_RENDER_OFFLOAD` causes the implicit layer `VK_LAYER_NV_optimus` to load; `__VK_LAYER_NV_optimus=NVIDIA_only` sorts NVIDIA GPUs first. Consequence for a farm: the NVIDIA implicit-layer manifest must be discoverable by the Vulkan loader next to the NVIDIA ICD, or Vulkan offload silently does nothing. (README text read; the farm consequence is my inference) | same as 1.1 | NVIDIA | as 1.1 | 2026-12-28 | high (README) / medium (inference) | pattern |
| 1.3 | `__NV_PRIME_RENDER_OFFLOAD_PROVIDER` selects a specific NVIDIA GPU by RandR provider name; NVIDIA's offload support requires X.Org xserver 1.20.7 or newer. The page fetched says nothing about Wayland or Xwayland. (read) | same as 1.1 | NVIDIA | as 1.1 | 2026-12-28 | high | version-compat |
| 1.4 | Mesa `DRI_PRIME` applies to both OpenGL and Vulkan. Forms: `N` (Nth non-default GPU), `pci-0000_02_00_0`, `vendor_id:device_id`. For Vulkan, "select" means the GPU is listed first; a trailing `!` exposes only that GPU. (read) | https://docs.mesa3d.org/envvars.html | Mesa project (latest docs) | "latest"; no version shown | 2026-12-28 | high | pattern |
| 1.5 | `MESA_VK_DEVICE_SELECT=list` prints devices; `vid:did!` equals `MESA_VK_DEVICE_SELECT_FORCE_DEFAULT_DEVICE=1` (only the default device is returned). These are served by Mesa's device-select layer. (read) | https://docs.mesa3d.org/envvars.html | Mesa project | "latest" | 2026-12-28 | high | pattern |
| 1.6 | nixpkgs Mesa builds the `device-select` Vulkan layer by default (vulkanLayers: device-select, intel-nullhw, overlay, screenshot, vram-report-limit). So a Mesa-only farm already carries the Mesa-side selector. (read) | https://raw.githubusercontent.com/NixOS/nixpkgs/master/pkgs/development/libraries/mesa/default.nix | NixOS/nixpkgs (master) | master at 2026-12-28 | 2026-12-28 | high | version-compat |
| 1.7 | Home Manager's non-NixOS GPU module ships a `prime-offload` script via `targets.genericLinux.nixGL.prime.installScript`; the manual says it is "independent from the rest of NixGL", is meant for use with the `/run/opengl-driver` approach, and also works on NixOS. This is the closest existing precedent for "farm + separate offload launcher". (read) | https://nix-community.github.io/home-manager/usage/gpu-non-nixos.html | nix-community / Home Manager manual | live manual; no date shown | 2026-12-28 | high | landscape |
| 1.8 | nixGL treats hybrid as a set of separate wrappers (`nixGLNvidiaBumblebee`, `nixGLIntel`), and recommends installing several for hybrid setups. (snippet) | https://github.com/nix-community/nixGL/blob/main/README.md | nix-community/nixGL | not read | 2026-12-28 | low | landscape |
| 1.9 | NixOS wiki: offload mode needs Turing or newer NVIDIA and Coffee Lake or newer Intel; the NixOS pattern is an `nvidia-offload` wrapper that sets the offload variables. (snippet) | https://wiki.nixos.org/wiki/Nvidia | NixOS wiki | not read | 2026-12-28 | low | pattern |

### Q2. WSL2

| # | Claim | Source URL | Publisher | pub_date / last-updated | Accessed | Confidence | Class |
|---|---|---|---|---|---|---|---|
| 2.1 | nixpkgs Mesa on master enables the `d3d12` gallium driver and the `microsoft-experimental` (dzn) Vulkan driver by default, with `directx-headers` in buildInputs. The driver is not what is missing on WSL. (read) | https://raw.githubusercontent.com/NixOS/nixpkgs/master/pkgs/development/libraries/mesa/default.nix | NixOS/nixpkgs | master at 2026-12-28 | 2026-12-28 | high | version-compat |
| 2.2 | NixOS-WSL issue #454 "Hardware acceleration does not work without LD_LIBRARY_PATH hacks" is still **open**: opened 2024-04-16, latest comment 2026-08-12, no linked fix PR. Users in 2026 still report llvmpipe fallback and black screens. (read) | https://github.com/nix-community/NixOS-WSL/issues/454 | nix-community/NixOS-WSL | 2024-04-16 → 2026-08-12 | 2026-12-28 | high | failure-report |
| 2.3 | Root cause reported in #454: strace shows Mesa's d3d12 driver looking for `libd3d12.so` only under Nix store paths and getting ENOENT, although the file exists in the WSL lib dir and in `/run/opengl-driver/lib`. The d3d12 driver `dlopen`s the Microsoft libraries by bare name, so RUNPATH on the *app* does not help; the reported workaround is `LD_LIBRARY_PATH=/run/opengl-driver/lib`. (read; the dlopen explanation is the reporter's diagnosis) | https://github.com/nix-community/NixOS-WSL/issues/454 | nix-community/NixOS-WSL | 2024–2026 | 2026-12-28 | medium | failure-report |
| 2.4 | The NixOS-WSL maintainer (SuperSandro2000) refused to set `LD_LIBRARY_PATH` by default: "LD_LIBRARY_PATH is a big foot gun and can easily cause weird and hard to debug loading errors." So the only known working fix conflicts with a no-env-var policy, and upstream agrees it is unsafe. (read) | https://github.com/nix-community/NixOS-WSL/issues/454 | nix-community/NixOS-WSL | 2024 | 2026-12-28 | high | failure-report |
| 2.5 | The Windows-provided vendor libraries pull extra non-Nix dependencies by soname: the Intel path needs `libedit.so.2` and `libtinfo` (nixpkgs libedit ships `.so.0`), the AMD path needs `libssl.so.3`. NVIDIA worked with the plain `LD_LIBRARY_PATH` workaround; Intel did not. (read) | https://github.com/nix-community/NixOS-WSL/issues/454 | nix-community/NixOS-WSL | 2024–2025 | 2026-12-28 | medium | failure-report |
| 2.6 | Other knobs users needed in #454: `GALLIUM_DRIVER=d3d12` (2025-09-19, still needed the LD_LIBRARY_PATH hack), `MESA_D3D12_DEFAULT_ADAPTER_NAME=Nvidia` to pick the adapter on hybrid machines, `LIBGL_KOPPER_DRI2=true` to get GL through Zink-on-dzn. dzn prints "not a conformant Vulkan implementation". (read) | https://github.com/nix-community/NixOS-WSL/issues/454 | nix-community/NixOS-WSL | 2024–2026 | 2026-12-28 | medium | failure-report |
| 2.7 | NixOS-WSL has a `wsl.useWindowsDriver` option that adds the WSL lib dir to the graphics `extraPackages` (so it is linked into `/run/opengl-driver/lib`); one user reported the farm was missing until a full reboot. (read, as cited by commenters) | https://github.com/nix-community/NixOS-WSL/issues/454 | nix-community/NixOS-WSL | 2024–2025 | 2026-12-28 | medium | pattern |

### Q3. Immutable / atomic distros

| # | Claim | Source URL | Publisher | pub_date / last-updated | Accessed | Confidence | Class |
|---|---|---|---|---|---|---|---|
| 3.1 | On Universal Blue images (Bazzite, Bluefin, Aurora) the root is a read-only composefs image; `mkdir /nix` and `chattr -i /` fail even as root, which breaks the older "remove immutable bit + bind-mount /var/lib/nix" installer path. (read) | https://dylanmtaylor.pages.dev/posts/2026-04-29-running-nix-package-manager-on-universal-blue-atomic-images | Dylan M. Taylor (personal blog) | 2026-04-29 | 2026-12-28 | medium (single blog, consistent with snippets 3.3) | failure-report |
| 3.2 | Working recipe in that post: `rpm-ostree kargs --append='root.transient=true'`, `/etc/ostree/prepare-root.conf` with `[composefs] enabled = yes` and `[root] transient = true` baked into the initramfs, then Determinate installer `install ostree`. At boot `nix-directory.service` creates `/nix` in the overlay and a `nix.mount` unit bind-mounts the persistent store. The post does not mention SELinux relabeling, `/run`, or graphics. (read) | same as 3.1 | Dylan M. Taylor | 2026-04-29 | 2026-12-28 | medium | pattern |
| 3.3 | Fedora has a change proposal making Nix an optional Fedora package (targeting Fedora 44), supporting daemon, single-user and rootless use on Atomic desktops; `/nix` as a top-level dir was approved. (snippet) | https://fedoraproject.org/wiki/Changes/Nix_package_tool | Fedora Project wiki | not read | 2026-12-28 | low | landscape |
| 3.4 | Home Manager's host-fix approach persists the farm with a `tmpfiles.d` file at `/etc/tmpfiles.d/non-nixos-gpu.conf`, because "the `/run` directory is volatile and disappears on reboot". `/etc` is writable on ostree systems, so the same mechanism is plausible there, but I found no report confirming it on an atomic distro. (manual text read; atomic applicability is my inference) | https://nix-community.github.io/home-manager/usage/gpu-non-nixos.html | Home Manager manual | live | 2026-12-28 | high (mechanism) / low (atomic applicability) | pattern |

### Q4. Non-systemd and init-less hosts

| # | Claim | Source URL | Publisher | pub_date / last-updated | Accessed | Confidence | Class |
|---|---|---|---|---|---|---|---|
| 4.1 | Home Manager's recommended non-NixOS method depends on `tmpfiles.d` and a one-time `sudo …/non-nixos-gpu-setup`; the manual is silent on non-systemd hosts and containers. That gap is unserved by the leading tool. (read) | https://nix-community.github.io/home-manager/usage/gpu-non-nixos.html | Home Manager manual | live | 2026-12-28 | high | landscape |
| 4.2 | No evidence retrieved on musl hosts or whether host NVIDIA userspace is glibc-only. Unverified belief, not a finding: NVIDIA ships its Linux userspace only against glibc. | — | — | — | 2026-12-28 | — | — |

### Q5. aarch64

| # | Claim | Source URL | Publisher | pub_date / last-updated | Accessed | Confidence | Class |
|---|---|---|---|---|---|---|---|
| 5.1 | nixpkgs Mesa master builds, with no per-platform conditionals on the gallium list: `asahi` (Apple AGX), `freedreno` (Adreno), `panfrost`, `lima`, `v3d` (Pi 4), `vc4` (Pi 0–3), `etnaviv`, `tegra`, `nouveau`, `virgl`, `zink`. Vulkan: `asahi`, `broadcom`, `freedreno`, `panfrost`, `nouveau` (NVK), `imagination`, `gfxstream`, `swrast`, plus `virtio`. So Asahi, Raspberry Pi and Adreno are covered by a pure-nixpkgs Mesa farm at the userspace-driver level. (read) | https://raw.githubusercontent.com/NixOS/nixpkgs/master/pkgs/development/libraries/mesa/default.nix | NixOS/nixpkgs | master at 2026-12-28 | 2026-12-28 | high | version-compat |
| 5.2 | Home Manager's NVIDIA instructions say to replace `x86_64` with `aarch64` in the driver download URL, so aarch64 desktop NVIDIA is an anticipated case. This is not Jetson/L4T. (read) | https://nix-community.github.io/home-manager/usage/gpu-non-nixos.html | Home Manager manual | live | 2026-12-28 | medium | landscape |
| 5.3 | For Jetson the only Nix route surfaced is `jetpack-nixos`, a NixOS module; no recipe was found for Nix apps on a stock L4T host. (snippet) | https://discourse.nixos.org/t/jetpack-nixos-nixos-module-for-nvidia-jetson-devices/23632 | NixOS Discourse | not read | 2026-12-28 | low | landscape |

### Q6. Nix install variants and nixpkgs skew

| # | Claim | Source URL | Publisher | pub_date / last-updated | Accessed | Confidence | Class |
|---|---|---|---|---|---|---|---|
| 6.1 | "*Technically* it's always been unsafe to run applications linked against `libgbm` from a different version of mesa"; "applications using `libgbm < 24.3` won't work with NixOS using `mesa >= 24.3` and vice versa"; nixos-unstable "recently merged what is intended to be the last such breaking change". Author: ElvishJerricco, 2025-03-01. Affected pairing in the thread: NixOS 24.11 system with apps from unstable. (read) | https://discourse.nixos.org/t/mesa-loader-failed-to-find-dri-gdm-so/61015 | NixOS Discourse | 2025-03-01 → 2025-03-13 | 2026-12-28 | high | version-compat |
| 6.2 | nixpkgs Mesa master is built with `libgbm-external = true` and takes `libgbm` as a separate input, i.e. libgbm is split from the drivers. This is the packaging that makes farm and app revisions independent for GBM from 24.3 on. (read) | https://raw.githubusercontent.com/NixOS/nixpkgs/master/pkgs/development/libraries/mesa/default.nix | NixOS/nixpkgs | master at 2026-12-28 | 2026-12-28 | high | version-compat |
| 6.3 | Skew still bites on NixOS in 2026: a user on stable who set `hardware.graphics.package` to unstable Mesa (the mechanism the 25.05 release notes advertise) reported Firefox showing the new Mesa string but no hardware acceleration, and Steam showing the old Mesa string. Posted 2026-05-14; no replies were visible, so the cause is undiagnosed. (read) | https://discourse.nixos.org/t/mesa-unstable-on-nixos-stable-in-2026/77618 | NixOS Discourse | 2026-05-14 | 2026-12-28 | medium (one unanswered report) | failure-report |
| 6.4 | The wrapper alternative has its own skew failure: Home Manager's manual says nixGL-style wrapping "injects libraries from Nixpkgs into the environment of wrapped programs", which can stop host programs launched from the wrapped one, with a `GLIBCXX_3.4.31 not found` example, and that this "manifests more often with Vulkan". This is the upstream argument for a farm over wrappers. (read) | https://nix-community.github.io/home-manager/usage/gpu-non-nixos.html | Home Manager manual | live | 2026-12-28 | high | failure-report |
| 6.5 | For host NVIDIA, Home Manager requires `targets.genericLinux.gpu.nvidia.version` and `.sha256` to match the host driver exactly, to be updated by hand on every host driver upgrade; nixGL's NVIDIA wrappers need `--impure` with flakes. A tool that detects the host version removes the main manual step in the leading alternative. (read) | https://nix-community.github.io/home-manager/usage/gpu-non-nixos.html | Home Manager manual | live | 2026-12-28 | high | landscape |
| 6.6 | The Determinate installer README states it sets `extra-nix-path = nixpkgs=flake:nixpkgs` and does not provision `~/.nix-channels` or run `nix-channel --update`; so `<nixpkgs>` resolves through the flake registry, to a moving revision. A Discourse report shows `<nixpkgs>` not found after a Determinate install, with root's `NIX_PATH` empty. A tool run as root must therefore not rely on `<nixpkgs>`. (snippet for both; inference is mine) | https://docs.rs/crate/nix-installer/latest/source/README.md ; https://discourse.nixos.org/t/getting-nixpkgs-not-found-error-with-nix-shell/42814 | Determinate Systems (crate README); NixOS Discourse | not read | 2026-12-28 | low | version-compat |

### Cross-cutting, decision-relevant

- The leading alternative today is Home Manager's `targets.genericLinux.gpu`: a farm at `/run/opengl-driver` recreated by `tmpfiles.d`, set up by one `sudo` command, with NVIDIA version pinned by hand (7 of the claims above come from that manual page). It needs Home Manager, systemd-tmpfiles and root. Standalone use, host NVIDIA autodetection, non-systemd hosts and containers are where a separate tool can differ.
- WSL2 is the one host class where a correct farm is known to be insufficient without a loader-path change (2.2–2.5).
- GBM skew has a hard floor at Mesa 24.3 on both sides (6.1). Below that floor a farm cannot serve the app.

## (b) Leads worth chasing next

1. **WSL d3d12 without `LD_LIBRARY_PATH`.** Read the Mesa d3d12 source for how it `dlopen`s `libd3d12.so`/`libdxcore.so`, and check whether nixpkgs could patch in an absolute path or RUNPATH to `/run/opengl-driver/lib` on `libgallium`. Also read the AMD debugging report linked in NixOS-WSL #454 on 2026-03-04 and `modules/wsl-distro.nix` (`useWindowsDriver`).
2. **Full thread and replies for "Mesa unstable on nixos-stable in 2026"** (only the opening post was served), plus the NixOS 25.05 and 25.11 release notes on `hardware.graphics.package`, for what still breaks beyond libgbm (LLVM, libstdc++, glibc in `libgallium`).
3. **nixpkgs `system-gbm.patch` and `GBM_BACKENDS_PATH` default** (seen at tangled.org mirror, 25.11-pre): confirm where nixpkgs libgbm looks for backends and whether NVIDIA's `nvidia-drm_gbm.so` must sit in `/run/opengl-driver/lib/gbm`.
4. **libglvnd EGL vendor JSON and Vulkan ICD/implicit-layer search paths in nixpkgs** (`/run/opengl-driver/share/glvnd/egl_vendor.d`, `share/vulkan/icd.d`, `implicit_layer.d`): the exact file list a single directory needs for Mesa + NVIDIA coexistence. Read the NVIDIA README "installed components" chapter and nixpkgs `addDriverRunpath`/libglvnd patches.
5. **Fedora `Changes/Nix_package_tool`** and Fedora 44/45 status; any SELinux policy for `/nix`; whether `tmpfiles.d` under `/etc` behaves normally on bootc/composefs.
6. **Determinate nix-installer README** (read directly) and the upstream installer's current channel behaviour; decide on a pin mechanism (flake lock shipped with the tool vs. user-chosen revision matching their apps).
7. **nix-system-graphics and nix-gl-host** READMEs: both named by the NixOS wiki page "Nixpkgs with OpenGL on non-NixOS" as alternatives; neither was read this run.
8. **Jetson**: jetpack-nixos source for which L4T libraries it places in the farm; NVIDIA L4T docs on the Tegra EGL/GBM stack.
9. **musl**: NVIDIA's supported-platform statement; Alpine `gcompat` reports; how Nix on Alpine (glibc store on a musl host) interacts with bind-mounted host libs.

## (c) Looked for and not found

- Any 2025–2026 report of Nix apps on a **non-NixOS hybrid laptop** (success or failure). Searches returned only NixOS-side threads and tool READMEs.
- Primary text on **libglvnd vendor selection** for GLX per-screen and EGL vendor ordering; the NVIDIA README chapter fetched covers only the environment variables.
- **Wayland/Xwayland** behaviour of NVIDIA offload, and GBM backend selection (`GBM_BACKEND`, `GBM_BACKENDS_PATH`): not on the Mesa envvars page nor the NVIDIA chapter read.
- **Microsoft's own WSL GPU / WSLg documentation** was not read (budget); `/dev/dxg`, `/usr/lib/wsl/lib` and CUDA-in-WSL details here come only from the NixOS-WSL issue.
- A **merged fix** for NixOS-WSL #454: none linked on the issue as of its latest comment (2026-08-12).
- **SteamOS, Ubuntu Core, openSUSE MicroOS**: nothing retrieved.
- **SELinux labels on `/nix`**: mentioned only in search snippets of older gists; not confirmed for 2026.
- **Alpine/Void/Artix, containers without init**: nothing retrieved.
- **Jetson on stock L4T with Nix**, **Qualcomm vendor blobs**: nothing beyond the nixpkgs Mesa driver list.
- **LLVM / libstdc++ / glibc skew** between farm and app: no source addressed it for the farm model; the only libstdc++ evidence is for the wrapper model (6.4).
- **Mesa version** currently in nixpkgs master: it is defined in `common.nix`, which was not fetched.
