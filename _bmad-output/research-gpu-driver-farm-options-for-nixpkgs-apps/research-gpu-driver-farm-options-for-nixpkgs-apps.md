---
title: 'Technical research: GPU driver farm options for nixpkgs apps on non-NixOS hosts and containers'
type: 'technical'
topic: 'GPU driver farm options for nixpkgs apps on non-NixOS hosts and containers'
decision: 'Which approach nix-opengl-driver should take to make nixpkgs GPU apps work on arbitrary non-NixOS hosts and in containers'
source: 'native run'
status: complete
preset: 'deep'
validation: 'high'
created: '2026-12-28'
updated: '2026-12-28'
claims_verified: 9
claims_unverified: 14
claims_disputed: 1
---

# Technical research: GPU driver farm options for nixpkgs apps on non-NixOS hosts and containers

**Decision this research serves:** which approach nix-opengl-driver should take to make nixpkgs GPU apps work on arbitrary non-NixOS hosts and in containers.

Shape: select. Two research rounds (13 digests in `digests/`), a cross-check of version claims, and a red-team pass. Confidence is marked per claim; "inference" means a researcher's reading of sources, not a sourced statement.

## Executive summary

**Do not continue the 2025 design as a standalone farm builder for systemd hosts. Reposition the tool around the three things nobody else does: detecting the host driver, delivering the driver directory without systemd, and delivering it inside containers.** Keep the driver directory itself as close as possible to what NixOS and Home Manager already build.

Three findings drive this:

1. **The host farm-builder niche is now occupied.** Home Manager ships `targets.genericLinux.gpu`, merged 2025-11-09, which builds a nixpkgs driver directory and links it at `/run/opengl-driver` after a one-time root setup step [1][2][3]. It is maintained, judging by its commit log and a mechanism rewrite in 2026 [4] (medium confidence). The wrappers it displaces are fading: nixGL's maintainer offered to hand it over in November 2026, with no handover recorded (single source) [8], and nix-gl-host has had no commit since 2024-11 and supports only proprietary NVIDIA [9].
2. **What Home Manager leaves open is exactly this project's stated goal.** It has no host NVIDIA detection (version and hash are pinned by hand) [1][2], no path without `systemd-tmpfiles` [2], no container or WSL handling [2], no 32-bit directory, no Vulkan loader or layers and no OpenCL [2]. Containers are unserved across the whole ecosystem: none of the sources found gives a working recipe for Nix GL apps in containers (limited search) [13][30][31].
3. **For containers, assembling the directory inside the container is better supported by the evidence than injecting it from the host.** NVIDIA's toolkit does not populate `/run/opengl-driver` [21]; no project was found that injects a Nix closure or Mesa through CDI; sharing the Nix store with a container has known pitfalls [28][29].

**Biggest caveat.** Two of the project's rules do not hold as absolutes. No route without environment variables has been reported for WSL2 [32] and does not apply to per-app hybrid GPU offload, which is environment-driven by design [33]. And a populated driver directory may not by itself keep host libraries out: nixpkgs loaders still read some host manifest directories [34][35] (the leak itself is an untested inference), and Home Manager has an open Vulkan crash that is a suspected instance, root cause unconfirmed [5].

## 1. Nix-side landscape

**Wrappers are in decline.** nixGL wraps each invocation and detects the NVIDIA version by reading `/proc/driver/nvidia/version` at evaluation time, which needs `--impure` under flakes [7]. Commit activity is low and there are no releases [7] (the last-push date was confirmed by an independent repository index; the rest is single-source). Its maintainer stated on 2026-11-04 that they no longer use it and offered to hand it over; no handover is recorded [8] (single source, medium confidence). Open issues are dominated by NVIDIA detection breaking on new driver series (titles only, medium confidence) [7]. nix-gl-host's last commit is 2024-11-21; it describes itself as alpha, supports only proprietary NVIDIA, and declines new driver contributions [9] (verified).

**The stated reason to prefer a driver directory over wrapping comes from Home Manager's own manual:** injected libraries are inherited by child processes and break host programs launched from a wrapped app, more often with Vulkan [1] (single source).

**Farm builders appear to share one mechanism.** NixOS `hardware.graphics` and Home Manager each build a `buildEnv` and create the link with a systemd-tmpfiles rule [15][2]; for nix-system-graphics this is inferred from a failure report [13] (medium confidence). NixOS's module has six options: `enable`, `enable32Bit`, `package`, `package32`, `extraPackages`, `extraPackages32` [15].

**Home Manager's module, read from source** (the options file [2] and, alongside it in the same directory, the driver environment and setup script files):

| Aspect | State |
|---|---|
| Contents | `mesa`, `libglvnd`, `libvdpau-va-gl`, `intel-media-driver` (x86_64). With NVIDIA: the driver, `nvidia-vaapi-driver`, `egl-wayland`, `egl-wayland2`, `egl-gbm` |
| Missing | 32-bit directory, Vulkan loader and layers, OpenCL, an extra-packages option |
| NVIDIA | Built from nixpkgs with `libsOnly`; `version` and `sha256` set by hand; activation only warns when the link is stale |
| Setup | One root command installs `/etc/tmpfiles.d/non-nixos-gpu.conf`, adds a GC root, runs `systemd-tmpfiles --create` |
| Other inits | None. A GNU Shepherd attempt (PR #8382) was closed unmerged on 2026-03-17 (medium confidence) |
| Containers, WSL | Not handled |

The boot service was replaced by the tmpfiles rule in May 2026 [4]. Its standalone predecessor, `exzombie/non-nixos-gpu`, is archived and deprecated in favour of Home Manager 25.11 [6] (verified). The module's stated goal is to mimic NixOS [4]; no recorded non-goals and no discussion of auto-detection were found in the originating pull request [3] (medium confidence).

**nix-system-graphics is near-dormant** (last code change 2024-10; unverified beyond the commit log) [11] and runs on system-manager, which officially supports NixOS, Ubuntu and Debian only [12] and failed in a Debian container in a December 2026 report [13].

**No upstream change to the mechanism was found.** No RFC, per-user driver path or loader-config proposal from 2024 to 2026 surfaced (negative result from a limited search, medium confidence). The NixOS wiki page on this topic lists nixGL, nix-gl-host and nix-system-graphics and mentions neither Home Manager's module nor containers [14].

**No project was found that both builds a driver directory and detects the host NVIDIA version** (negative result, medium confidence).

## 2. Containers and CDI

**CDI can carry a driver directory.** A spec's `containerEdits` may hold arbitrary bind mounts, device nodes, environment and hooks [16].

**Runtime support is broad.** Docker enabled CDI by default in 28.2.0 [18] (the dockerd reference says 28.3.0; the merged change and release notes say 28.2.0, so this was corrected during verification). From 29.2.0, `--gpus` uses CDI for NVIDIA where possible and rootless CDI directories exist [19]. Podman accepts CDI device names in `--device` since 4.1.0 per NVIDIA's documentation [20]; Podman's own option page as retrieved does not mention CDI [24] (medium confidence).

**NVIDIA's toolkit does not serve Nix-built apps on its own.** Its hook runs the host's `ldconfig` against the container root and only touches the container's linker cache [21]. Driver libraries are mounted at the same path they have on the host, so their location inside the container varies by host distro; manifests are remapped to fixed standard paths such as `/usr/share/glvnd/egl_vendor.d` and `/etc/vulkan/icd.d` [22]. A refresh service has owned the generated spec since toolkit 1.18.0 [20], so editing that file in place on a non-NixOS host is fragile (inference).

**NixOS already post-processes NVIDIA's spec.** Its module appends mounts for `/run/opengl-driver`, the driver's store path and glibc [17] (single publisher, unverified independently). This was broken between May and November 2025 when `/nix` was mounted into the container, affecting Podman, distrobox and Docker [46].

**Intel's published CDI spec is device nodes only.** Intel's CDI generator emits `/dev/dri` nodes with no libraries [25]. No project was found that writes a CDI spec for a Nix closure or for Mesa (limited search).

**Dev-container tooling has no first-class CDI field.** The devcontainers CLI passes `runArgs` through verbatim, and `hostRequirements.gpu` adds `--gpus all` only when Docker reports an NVIDIA runtime [23]. A custom device therefore has to be named by hand in `runArgs`.

**No working recipe for Nix GL apps in containers was found** (limited search; issue trackers were not searched one by one).

- Mounting a host-built driver directory appears only as a suggestion [13].
- Sharing the store loses the validity database or hides the image's own store [28]; one report traced a failed NVIDIA CDI injection to a store mount [29].
- The approaches people reported working use environment variables: `LD_LIBRARY_PATH=/usr/lib64` for runtime-injected NVIDIA libraries in a 2022 compute case [30], and `LIBGL_DRIVERS_PATH` for software rendering in a Nix build sandbox [31].
- `distrobox --nvidia` bind-mounts host NVIDIA libraries and manifests into standard `/usr/lib` paths [27].

**How other ecosystems handle the same problem.** Flatpak ships its own Mesa and an NVIDIA extension matched to the host kernel module version (low confidence, older sources); apps break after a host driver update until the extension catches up [26]. Snap's `gpu-2404` interface relies on a wrapper script that exports environment variables [50]. None of the ecosystems surveyed loads host distro Mesa into a foreign runtime (pattern observed across sources, medium confidence).

**Display forwarding.** VS Code Dev Containers forwards X11 when the host has `DISPLAY` set, and Wayland only for WSL folders, per its 1.75 release notes [47]. Evidence on current Wayland handling is thin.

## 3. Host variety

**Loaders fall back to host paths even when the driver directory exists.** The libglvnd row is read from nixpkgs [34]. The vulkan-loader row is derived: nixpkgs sets only the configuration directory [35], and the fallback comes from the upstream loader's documentation (medium confidence). The other rows come from nixpkgs package files recorded in `digests/host-variety-r2-3.md`.

| Loader in nixpkgs | Driver directory path | Host fallback |
|---|---|---|
| libglvnd (EGL) | `share/glvnd/egl_vendor.d` | `/etc/glvnd/egl_vendor.d`, `/usr/share/glvnd/egl_vendor.d` |
| vulkan-loader | `share/vulkan/icd.d` | `/usr/share/vulkan/icd.d` (not `/etc/vulkan`) |
| libva | `lib/dri` | `/usr/lib/dri` and multiarch directories |
| ocl-icd, libvdpau, libgbm | `etc/OpenCL/vendors`, `lib/vdpau`, `lib/gbm` | none |

The directory wins only by being searched first. A host manifest with an absolute path can still pull a host-built library into a Nix process (inference from source). Home Manager's open issue of a Vulkan segfault involving the host's `libGLX_nvidia` is a suspected instance; its root cause is unconfirmed [5].

**Hybrid GPUs fit the model.** The file set is the union of Mesa's and NVIDIA's files in one directory, including NVIDIA's implicit Vulkan layer manifest and both GBM backends (medium confidence, assembled from source). Selecting the GPU per app is done with environment variables by design: `__NV_PRIME_RENDER_OFFLOAD=1`, plus `__GLX_VENDOR_LIBRARY_NAME=nvidia` for GLX [33]. NVIDIA's EGL external platform manifests are found through `/etc/egl/egl_external_platform.d`, which Home Manager's setup links [2] (the reason is inferred from what the NixOS module does).

**No route without environment variables has been reported for WSL2.** The evidence is from NixOS-WSL; applying it to other distros under WSL2 is an inference. NixOS-WSL issue #454 has been open since 2024-04-16; the only reported fix is `LD_LIBRARY_PATH=/run/opengl-driver/lib`, which the maintainer declines to enable by default [32]. Mesa in nixpkgs does build the `d3d12` driver [48].

**Version skew between the directory and the app has a floor at Mesa 24.3.** The GBM backend split landed in 24.3.0 [38] (snippet-level check, medium confidence); per a nixpkgs maintainer, drivers and apps on the same side of that line work together and across it they do not [37] (single source for the "both directions" half).

**aarch64.** nixpkgs Mesa builds the asahi, freedreno, panfrost, v3d and related drivers without platform conditionals [48]. Jetson was found only as a NixOS-specific project (snippet, low confidence).

**Nix install styles.** One report shows root's Nix path empty under the Determinate installer, which provisions no channels [49] (low confidence). If so, `import <nixpkgs>` is not reliable for a tool run as root.

**Thin coverage.** Immutable distros (one blog post on installing Nix, nothing on graphics), non-systemd hosts, and musl hosts.

## 4. Driver-stack changes since early 2025

**Mesa.** Current series is 26.3 [41] (verified; the 26.3.0 release date is disputed between 4 and 9 November 2026). Clover was removed in 25.2.0, along with X11 DRI2 and the old DRI interfaces, and drivers are now opened with `RTLD_LOCAL` [39]. The VDPAU frontend was removed in 25.3.0, so `lib/vdpau` matters only for NVIDIA [40].

**nixpkgs packaging.** `mesa.drivers` is a deprecated alias; libgbm is a separate package; Mesa's OpenCL is RusticL only, in `mesa.opencl` [48]. `amdvlk` was removed in NixOS 25.11 (single source: NixOS release notes, recorded in `digests/driver-stack-r1-6.md`).

**NVIDIA in nixpkgs.** `mkDriver` and `libsOnly` still exist; only `sha256_64bit` is always required [42]. Pinned production is 620.85.02 [42] (release verified independently). Two costs appeared for the nixpkgs-built route:

- Since a nixpkgs commit of 2026-03-11, the built driver no longer contains the EGL external platform libraries or manifests; the NixOS module adds `egl-wayland`, `egl-gbm`, `egl-wayland2` and `egl-x11` separately [43] (read via a mirror, medium confidence).
- Datacenter and Vulkan-beta builds need an explicit download URL; a version string alone does not locate them [42].

**NVIDIA's documented library set changed little between 570 and 620** (620 adds `libnvidia-present`) [44] (medium confidence: compared from the two READMEs, which are themselves incomplete inventories). Both branches ship `/usr/share/nvidia/files.d/sandboxutils-filelist.json`, NVIDIA's own list of driver files for container runtimes [44].

**glibc.** NVIDIA states a minimum glibc of 2.27 for 620.85.02 and nothing about newer versions or symbol usage [45] (single publisher).

## Cross-dimension insights

1. **The project's distinctive value has moved.** In 2025 the claim was "a declarative driver directory with auto-detection". Home Manager now owns the directory half for systemd hosts. Detection plus delivery (other inits, containers) is the remaining gap, and both audiences in the requirements depend on it.
2. **The same in-container step serves NVIDIA and Mesa.** NVIDIA's toolkit leaves manifests at standard paths inside the container, but its library directory follows the host distro and must be discovered [22]; `distrobox --nvidia` uses the guest's standard library paths [27]. A tool run inside the container can find those and link them into `/run/opengl-driver` and add nixpkgs Mesa, with only the standard GPU flag on the host side (inference; untested).
3. **The libc-ABI invariant needs a test, not just a rule.** Because loaders read host manifest directories [34][35], "never host Mesa" may not be guaranteed by populating the directory (inference, untested). It has to be checked on a host that has its own Mesa and NVIDIA manifests installed.
4. **Tracking NVIDIA by hand is where tools in this niche die.** nixGL's open issues [7] and the project's own hand-maintained library patterns are the same burden. NVIDIA's shipped file list [44] and nixpkgs's builder [42] are the two ways to stop carrying it.

## Contrary evidence

The red-team pass tested three draft conclusions.

- **"A dedicated tool is still worth building": survives with a caveat.** The strongest counter-argument is that the directory-building job is already in-tree in Home Manager [1][2], its standalone predecessor was archived [6], and small single-maintainer tools here go dormant [8][9]. The conclusion holds only for the gap named above, and only if the tool avoids duplicating the directory expression.
- **"A fixed directory with no environment variables suits containers too": revised.** WSL2 is reported failing with the directory populated [32]; one directory cannot serve apps on both sides of the Mesa 24.3 line [37]; NixOS's CDI injection was broken for about six months [46]; populating `/run` needs root. The sources that criticise the fixed path criticise `LD_LIBRARY_PATH` more [32][36]. The rule is now scoped to native Linux with nixpkgs-built apps.
- **"Reusing host NVIDIA libraries is safe": revised.** A nixpkgs maintainer argues such approaches "would only really work on glibc and maybe libstdc++" and that libGL has failed through other libraries [36]; nix-gl-host has an unanswered issue since 2023 about host libc and libstdc++ leaking in [10]. No first-hand crash report of NVIDIA's userspace in a Nix process was found, so direct counter-evidence is thin. The claim is restated as a fallback that must be tested, not as safe by design.

## Decision matrix

Hard gates: no environment wrapping by the tool; never host distro Mesa; NVIDIA the only host-sourced exception; serves end users on hosts and developers in containers.

**Cut at the gates:** nixGL and nix-gl-host (environment wrapping; nix-gl-host also has no Mesa). nix-system-graphics and Home Manager as-is (no container path, systemd only). Home Manager is scored below for reference.

Scores are 1 to 5; weights are proposals and can be changed.

| Criterion | Weight | A. Standalone tool, own directory expression | B. Thin layer: detection and delivery, directory aligned with NixOS/Home Manager | C. Container-only tool, hosts left to Home Manager | Ref. Home Manager as-is |
|---|---|---|---|---|---|
| Zero per-app effort | 20 | 5 | 5 | 4 | 4 |
| Arbitrary hosts | 25 | 4 | 4 | 2 | 2 |
| Container ergonomics | 20 | 4 | 4 | 4 | 1 |
| Windowed and offscreen rendering | 10 | 4 | 4 | 4 | 3 |
| Low maintenance for us | 25 | 2 | 4 | 4 | 5 |
| **Weighted total** | 100 | **370** | **420** | **350** | 305 |

The only cell that separates A from B is maintenance. It rests on the evidence that hand-tracking the driver stack is the failure mode in this niche [7][9] and that nixpkgs changed the NVIDIA packaging under existing tools in 2026 [43].

## Recommendations

1. **Pick B: reposition as a thin detection-and-delivery layer.** Build the directory from the same pieces NixOS uses (`hardware.graphics` package set plus the NVIDIA EGL platform packages) and do not maintain a separate package list. Confidence: medium-high; rests on verified landscape claims [2][9] and one medium-confidence nixpkgs change [43]. Feeds: architecture spine.
   - **Runner-up A** wins if alignment proves impractical, for example if the NixOS pieces cannot be reused outside a module.
   - **Strongest argument against B:** the remaining gap may be small enough to contribute to Home Manager directly. No recorded objection to auto-detection there was found [3], so ask before building.
   - **Cheapest hedge:** make detection usable on its own (print the NVIDIA version and hash in the form Home Manager's options take), so the work is useful even if the directory half is dropped.
2. **Make in-container assembly the first container route.** Run the tool at image build or container start; discover and link runtime-injected NVIDIA files (manifests are at standard paths; the library directory varies by host); add nixpkgs Mesa. Defer a custom CDI device. Confidence: low to medium; no working precedent was found for either route [13][21], and this one is untested. Feeds: PRD scope, architecture.
3. **Scope the no-environment-variable rule.** State that the tool never sets variables, that per-app GPU selection on hybrid hosts is the user's variable [33], and that WSL2 is unsupported until an env-free route exists [32]. Confidence: medium-high. Feeds: `DESIGN.md` invariants.
4. **Add a host-leak test to the acceptance criteria.** On a host with distro Mesa and NVIDIA manifests installed, verify that no host-built library is loaded by a nixpkgs app. Confidence: low to medium (the mechanism is inferred from source [34][35]; one suspected report with no confirmed root cause [5]). Feeds: test strategy.
5. **NVIDIA: nixpkgs-built on hosts, host files in containers and as fallback.** On hosts, build the matching version from nixpkgs and add the EGL platform packages [43]. In containers, and when a version cannot be fetched [42], use host files, driven by NVIDIA's shipped file list [44] in place of hand-maintained patterns. This recommendation rests on low-confidence safety evidence for host reuse [10][36][45] and says so: treat it as a tested fallback.
6. **Pin nixpkgs inside the tool** and state a supported floor of Mesa 24.3 for apps [37][38]. Confidence: medium (the Nix-path evidence is low confidence [49]).
7. **Drop from scope until asked:** VDPAU for Mesa [40], Clover [39], `amdvlk`.

## Open questions

1. Would Home Manager's maintainers accept host NVIDIA detection or a non-systemd setup path? Answer: ask on the module's issue tracker.
2. Does in-container assembly work end to end with NVIDIA's toolkit on Docker and Podman? Answer: a prototype on one NVIDIA host.
3. Do host manifest fallbacks actually load host libraries on Ubuntu or Fedora with a populated directory? Answer: the test in recommendation 4.
4. Is NVIDIA's `sandboxutils-filelist.json` complete enough to replace hand-maintained patterns? The README omits files that nixpkgs's builder handles [42][44]. Answer: diff the list against an installed driver.
5. Can WSL2 work with a RUNPATH on the directory's own Mesa libraries? Untested candidate from round two.
6. Immutable distros, non-systemd hosts and musl hosts were not covered adequately. Answer: a Deepen run or hands-on tests.
7. Current Wayland forwarding in dev-container tools.

## Addendum: requirement added after the run (2026-12-28)

The project owner added a hard gate after reading this report: **the tool must work for people who do not write Nix configuration per machine.** Home Manager's module serves Nix users who declare each machine's setup; it cannot be the delivery vehicle. This is a requirement from the owner, not a research finding.

Effect on the selection:

- **Home Manager as-is and option C fail the new gate.** C left hosts to Home Manager.
- **A and B remain, and B is still the pick.** B is a standalone tool: "aligned with NixOS and Home Manager" means reusing the same nixpkgs packages for the directory, not depending on Home Manager.
- **Detection moves from gap-filler to core.** One install artifact must produce the right directory on any machine with no input.
- **Dropped from recommendation 1:** asking Home Manager's maintainers before building, and the hedge of emitting values for Home Manager's options. Both remain possible side contributions.

## Source appendix

| # | Supports | Publisher | Pub date | Accessed | Confidence |
|---|---|---|---|---|---|
| [1] | Home Manager GPU on non-NixOS: mechanism, wrapper critique, manual NVIDIA pin | [Home Manager manual](https://nix-community.github.io/home-manager/usage/gpu-non-nixos.html) | undated (master) | 2026-12-28 | high |
| [2] | Home Manager module contents, setup script, limits | [home-manager source](https://raw.githubusercontent.com/nix-community/home-manager/master/modules/targets/generic-linux/gpu/default.nix) | master, 2026-11 | 2026-12-28 | high |
| [3] | Module merged 2025-11-09 | [home-manager PR #8057](https://github.com/nix-community/home-manager/pull/8057) | 2025-11-09 | 2026-12-28 | medium |
| [4] | Boot service replaced by tmpfiles rule; goal to mimic NixOS | [home-manager PR #9258](https://github.com/nix-community/home-manager/pull/9258) | 2026-05-05 | 2026-12-28 | medium |
| [5] | Open Vulkan segfault from host `libGLX_nvidia` | [home-manager issue #9581](https://github.com/nix-community/home-manager/issues/9581) | 2026-07-01 | 2026-12-28 | medium |
| [6] | Predecessor archived, deprecated for Home Manager 25.11 | [exzombie/non-nixos-gpu](https://github.com/exzombie/non-nixos-gpu) | 2025-11-17 | 2026-12-28 | high |
| [7] | nixGL mechanism, activity, open issue themes | [nix-community/nixGL](https://github.com/nix-community/nixGL) | 2026-11-04 | 2026-12-28 | high |
| [8] | nixGL maintainer handover | [nixGL issue #224](https://github.com/nix-community/nixGL/issues/224) | 2026-11-04 | 2026-12-28 | medium |
| [9] | nix-gl-host dormant, alpha, NVIDIA only | [numtide/nix-gl-host](https://github.com/numtide/nix-gl-host) | 2024-11-21 | 2026-12-28 | high |
| [10] | Host libc/libstdc++ leaking into nix-gl-host | [nix-gl-host issue #9](https://github.com/numtide/nix-gl-host/issues/9) | 2023 | 2026-12-28 | medium |
| [11] | nix-system-graphics activity | [soupglasses/nix-system-graphics commits](https://github.com/soupglasses/nix-system-graphics/commits/main) | 2025-11-16 | 2026-12-28 | medium |
| [12] | system-manager supported distros | [numtide/system-manager](https://github.com/numtide/system-manager) | 2026 | 2026-12-28 | medium |
| [13] | Container failure and suggested routes | [NixOS Discourse 81570](https://discourse.nixos.org/t/equivalent-to-hardware-graphics-enable-true-through-nix-package-manager/81570) | 2026-12 | 2026-12-28 | medium |
| [14] | Wiki lists wrappers and nix-system-graphics only | [NixOS wiki](https://wiki.nixos.org/wiki/Nixpkgs_with_OpenGL_on_non-NixOS) | 2026-06-03 | 2026-12-28 | high |
| [15] | NixOS `hardware.graphics` mechanism and options | [nixpkgs graphics.nix](https://raw.githubusercontent.com/NixOS/nixpkgs/master/nixos/modules/hardware/graphics.nix) | master | 2026-12-28 | high |
| [16] | CDI spec capabilities | [CDI SPEC.md](https://raw.githubusercontent.com/cncf-tags/container-device-interface/main/SPEC.md) | main | 2026-12-28 | high |
| [17] | NixOS module post-processes NVIDIA's CDI spec (`default.nix` and `cdi-generate.nix`) | [nixpkgs nvidia-container-toolkit module](https://github.com/NixOS/nixpkgs/blob/master/nixos/modules/services/hardware/nvidia-container-toolkit/default.nix) | master | 2026-12-28 | medium |
| [18] | Docker CDI default in 28.2.0 | [moby PR #49963](https://github.com/moby/moby/pull/49963) | 2025-05-15 | 2026-12-28 | high |
| [19] | Docker 29.2.0 `--gpus` via CDI, rootless CDI | [Docker Engine 29 release notes](https://github.com/docker/docs/blob/main/content/manuals/engine/release-notes/29.md) | 2026 | 2026-12-28 | medium |
| [20] | Toolkit CDI support and refresh service | [NVIDIA Container Toolkit docs](https://docs.nvidia.com/datacenter/cloud-native/container-toolkit/latest/cdi-support.html) | 2026 | 2026-12-28 | medium |
| [21] | `update-ldcache` hook behaviour | [nvidia-container-toolkit source](https://github.com/NVIDIA/nvidia-container-toolkit/blob/main/cmd/nvidia-cdi-hook/update-ldcache/update-ldcache.go) | main | 2026-12-28 | high |
| [22] | Container paths of libraries and manifests (`graphics.go`, `mounts.go`) | [nvidia-container-toolkit graphics.go](https://github.com/NVIDIA/nvidia-container-toolkit/blob/main/internal/discover/graphics.go) | main | 2026-12-28 | medium |
| [23] | devcontainers `runArgs` and GPU handling | [devcontainers CLI source](https://github.com/devcontainers/cli/blob/main/src/spec-node/singleContainer.ts) | main | 2026-12-28 | medium |
| [24] | Podman CDI devices | [Podman device option docs](https://github.com/containers/podman/blob/main/docs/source/markdown/options/device.md) | main | 2026-12-28 | medium |
| [25] | Intel CDI is device nodes only | [Intel device plugins docs](https://intel.github.io/intel-device-plugins-for-kubernetes/cmd/gpu_plugin/cdi.html) | undated | 2026-12-28 | medium |
| [26] | Flatpak NVIDIA breakage after host update | [Fedora Discussion](https://discussion.fedoraproject.org/t/nvidia-flatpak-opengl-error-after-every-driver-update/182187) | 2026-03 | 2026-12-28 | medium |
| [27] | `distrobox --nvidia` mount targets | [distrobox-init 1.8.2.4](https://raw.githubusercontent.com/89luca89/distrobox/1.8.2.4/distrobox-init) | tag 1.8.2.4 | 2026-12-28 | medium |
| [28] | Pitfalls of sharing the Nix store | [NixOS Discourse 9733](https://discourse.nixos.org/t/sharing-nix-store-between-containers/9733) | 2020 to 2025 | 2026-12-28 | medium |
| [29] | Store mount broke CDI injection | [NixOS Discourse 67369](https://discourse.nixos.org/t/distrobox-nvidia-container/67369) | 2025-07-30 | 2026-12-28 | low |
| [30] | NVIDIA in a Nix-built image via `LD_LIBRARY_PATH` | [NixOS Discourse 21122](https://discourse.nixos.org/t/accessing-gpus-inside-a-nix-generated-docker-container/21122) | 2022 | 2026-12-28 | low |
| [31] | Software rendering needed env vars | [NixOS Discourse 40099](https://discourse.nixos.org/t/test-packages-with-opengl-dependency/40099) | 2024-02 | 2026-12-28 | medium |
| [32] | WSL2 needs `LD_LIBRARY_PATH` | [NixOS-WSL issue #454](https://github.com/nix-community/NixOS-WSL/issues/454) | 2024-04-16, updated 2026-08-12 | 2026-12-28 | medium |
| [33] | PRIME render offload variables | [NVIDIA README 580.95.05](https://download.nvidia.com/XFree86/Linux-x86_64/580.95.05/README/primerenderoffload.html) | 2025 | 2026-12-28 | high |
| [34] | libglvnd search paths in nixpkgs | [nixpkgs libglvnd](https://raw.githubusercontent.com/NixOS/nixpkgs/master/pkgs/by-name/li/libglvnd/package.nix) | master | 2026-12-28 | high |
| [35] | vulkan-loader search paths in nixpkgs | [nixpkgs vulkan-loader](https://raw.githubusercontent.com/NixOS/nixpkgs/master/pkgs/by-name/vu/vulkan-loader/package.nix) | master | 2026-12-28 | medium |
| [36] | Limits of host-library approaches | [NixOS Discourse 42022](https://discourse.nixos.org/t/help-understanding-the-libgl-abi-problem-and-possible-solutions/42022) | 2024-03-24 | 2026-12-28 | medium |
| [37] | Mesa 24.3 GBM compatibility line | [NixOS Discourse 61015](https://discourse.nixos.org/t/mesa-loader-failed-to-find-dri-gdm-so/61015) | 2025-03-01 | 2026-12-28 | medium |
| [38] | GBM backend split landed in Mesa 24.3.0 | [steam-runtime issue #797](https://github.com/ValveSoftware/steam-runtime/issues/797) | about 2026-01 | 2026-12-28 | medium |
| [39] | Mesa 25.2.0 removals and loader change | [Mesa 25.2.0 release notes](https://docs.mesa3d.org/relnotes/25.2.0.html) | 2025 | 2026-12-28 | high |
| [40] | VDPAU frontend removed in 25.3.0 | [Mesa 25.3.0 release notes](https://docs.mesa3d.org/relnotes/25.3.0.html) | 2025 | 2026-12-28 | high |
| [41] | Mesa 26.3 current series | [Mesa 26.3.0 release notes](https://docs.mesa3d.org/relnotes/26.3.0.html) | 2026-11 | 2026-12-28 | high |
| [42] | nixpkgs NVIDIA builder, versions, hashes, URLs (`generic.nix`, with `default.nix` and `builder.sh` in the same directory) | [nixpkgs nvidia-x11](https://raw.githubusercontent.com/NixOS/nixpkgs/master/pkgs/os-specific/linux/nvidia-x11/generic.nix) | master | 2026-12-28 | high |
| [43] | EGL platform libraries removed from built driver | [nixpkgs commit 78f6ee7b (mirror)](https://code.ornl.gov/nix/nixpkgs/-/commit/78f6ee7ba2ff786906dc3525a97f52c5912cc042) | 2026-03-11 | 2026-12-28 | medium |
| [44] | NVIDIA 620 installed components and file list | [NVIDIA README 620.85.02](https://download.nvidia.com/XFree86/Linux-x86_64/620.85.02/README/installedcomponents.html) | 2026-12 | 2026-12-28 | high |
| [45] | NVIDIA minimum glibc 2.27 | [NVIDIA README 620.85.02 requirements](https://download.nvidia.com/XFree86/Linux-x86_64/620.85.02/README/minimumrequirements.html) | 2026-12 | 2026-12-28 | medium |
| [46] | NixOS CDI injection broken for Podman, 2025 | [nixpkgs issue #412324](https://github.com/NixOS/nixpkgs/issues/412324) | 2025-05-30 | 2026-12-28 | medium |
| [47] | VS Code X11 and Wayland forwarding | [VS Code remote release notes 1.75](https://raw.githubusercontent.com/microsoft/vscode-docs/main/remote-release-notes/v1_75.md) | 2023 | 2026-12-28 | low |
| [48] | nixpkgs Mesa outputs and drivers built | [nixpkgs mesa](https://raw.githubusercontent.com/NixOS/nixpkgs/master/pkgs/development/libraries/mesa/default.nix) | master | 2026-12-28 | high |
| [49] | Determinate installer provisions no channels | [nix-installer README](https://docs.rs/crate/nix-installer/latest/source/README.md) | undated | 2026-12-28 | low |
| [50] | Snap `gpu-2404` wrapper contract | [Ubuntu Discourse](https://discourse.ubuntu.com/t/the-gpu-2404-snap-interface/44251) | 2024 | 2026-12-28 | medium |

## Staleness map

Computed from the claims ledger with the technical pack's freshness windows (versions and compatibility 1 month; ecosystem health and failure reports 6 months; landscape 12 months; patterns 24 months). Every source was read on 2026-12-28, so the dates below count from then.

| Re-check by | Class | Claims |
|---|---|---|
| 2027-01-28 | Versions and compatibility | Docker CDI defaults and `--gpus` behaviour; NVIDIA Container Toolkit version; Mesa series and removals; nixpkgs NVIDIA pin and `mkDriver` contents; NVIDIA glibc minimum; Mesa 24.3 GBM line |
| 2027-06-28 | Ecosystem health, failure reports | nixGL handover outcome; nix-gl-host and nix-system-graphics activity; NixOS-WSL #454; Home Manager #9581 |
| 2027-12-28 | Landscape | Home Manager module scope and limits; absence of an upstream mechanism change; absence of a container solution |
| 2028-12-28 | Patterns | Loader host fallbacks; NVIDIA hook behaviour; NixOS CDI post-processing; NVIDIA's shipped file list |

The ledger's own computation, which counts from each source's publication date, already marks the Docker, nix-gl-host and nix-system-graphics claims as past their window; they were re-read on the access date. The earliest re-check is 2027-01-28. A selection report older than two quarters should be refreshed before anyone acts on it.
