# Red-team digest r2-6: disconfirming evidence for three conclusions

- Role: skeptical web researcher. Evidence is web-only; no repository files were read.
- Accessed: 2026-12-28 for every source below.
- Budget used: 7 searches, 11 page fetches, 11 distinct fetched sources.
- Confidence scale: high = primary source read directly; medium = primary source, but the claim is one poster's report or an inference from it; low = seen only in a search-result snippet, page not opened.
- Dates are as the fetched page reported them. Page fetches were summarised by a small model, so the quotes below are as relayed and were not checked against raw HTML.

## Conclusion 1: a dedicated standalone auto-detecting farm builder is still worth building

### Disconfirming findings

| # | Claim | Source | Publisher | pub_date | Confidence |
|---|---|---|---|---|---|
| 1.1 | Home Manager ships the same mechanism: `targets.genericLinux.gpu` "builds a directory containing GPU libraries", a one-time sudo script installs a `tmpfiles.d` config that links it to `/run/opengl-driver` on boot, and activation warns when it needs refreshing. It is on by default when `targets.genericLinux.enable` is set. The manual calls this route cleaner than nixGL wrapping. | https://nix-community.github.io/home-manager/usage/gpu-non-nixos.html | Home Manager manual (nix-community) | undated, live manual | high |
| 1.2 | The standalone predecessor of that module was absorbed and closed: "This repository was archived by the owner on Nov 17, 2025"; README says "DEPRECATED ... This functionality is part of Home Manager as of release 25.11." | https://github.com/exzombie/non-nixos-gpu | exzombie (GitHub) | archived 2025-11-17 | high |
| 1.3 | The best-known small tool in the niche lost its maintainer. In "Status of project" (#224, opened 2026-06-05), guibou wrote on 2026-11-04 that they no longer use nixGL, have no NVIDIA or AMD hardware, are burnt out, and "nobody appeared who would like to be a maintainer". Two volunteers replied; no handover is recorded. | https://github.com/nix-community/nixGL/issues/224 | nix-community/nixGL issue tracker | 2026-06-05 to 2026-11-06 | high |
| 1.4 | Auto-detection of the NVIDIA version is the part that keeps breaking in nixGL: open issues "Version auto detection failing with 595.71.05 and 610.43.02" (#220, 2026-05-01), "Version auto detection failing with 590.48.01" (#217, 2026-01-04), "Version file format change with open source NVIDIA drivers" (#186, 2024-12-26). 79 issues open. | https://github.com/nix-community/nixGL/issues | nix-community/nixGL issue tracker | 2024-12-26 to 2026-10-31 | high (titles only; bodies not read) |
| 1.5 | nix-gl-host, the other auto-detecting tool, is still "Current status: alpha", says "The code needs to be cleaned up and rewritten before scaling to more drivers" and "we won't accept new driver contributions at this time"; tested only on Ubuntu 20.04 and 22.04. | https://github.com/numtide/nix-gl-host | numtide (GitHub) | undated README | high for the README text; last-commit date not retrieved |
| 1.6 | Nix core developers are pessimistic about any out-of-tree fix for this problem class: vcunat (2024-03-22) "I can't recall anything hopeful"; wrapping would make packages "even less pure than they're now". Impurity is a recurring objection in the thread. | https://discourse.nixos.org/t/help-understanding-the-libgl-abi-problem-and-possible-solutions/42022 | NixOS Discourse | 2024-03-22 to 2024-03-24 | high |

### Evidence that cuts the other way (found while looking for the bear case)

- The Home Manager module has no auto-detection: "The Nvidia driver version **must** match the host system", set by hand with a prefetched `sha256` (1.1). The archived repo says "You will need to update the configuration whenever the driver in the base OS is updated" (1.2).
- It depends on `tmpfiles.d`, a systemd facility, and requires adopting Home Manager. The manual does not address non-systemd hosts or containers (1.1).
- One 2026-04-07 Discourse thread about an eval failure in `targets.genericLinux.gpu.drivers` was a stale flake input, not a module bug, so it is not evidence of dissatisfaction: https://discourse.nixos.org/t/confusing-home-manager-behavior-around-targets-genericlinux-gpu-enable/76883 (high).

### Not found

- No statement that a Nix installer (official or Determinate) plans to create `/run/opengl-driver`. Not searched specifically; one query on upstream mechanism change returned none.
- No evidence that nixpkgs plans to retire `/run/opengl-driver`. Nothing retrieved on nix-system-graphics' maintenance state (it appeared only as a wiki listing in a search snippet).
- No user survey or adoption figures for any of these tools.

### Strongest counter-argument

The farm-building half of this tool is now a default-on, in-tree Home Manager feature whose standalone ancestor was archived as redundant, so the only differentiators left are NVIDIA version auto-detection and independence from Home Manager and systemd. Auto-detection is exactly the component that breaks on every NVIDIA version-format change in nixGL, and the single-maintainer tools that carried it (nixGL, nix-gl-host) are respectively orphaned and frozen in alpha.

### Verdict: survives with caveat

It survives only as a narrower claim. The retrieved evidence shows a real gap (manual version pinning, systemd dependency, Home Manager dependency, no container story), but it also shows that the general "build a farm from nixpkgs" job is solved upstream and that standalone tools here have a poor survival record. The conclusion should name the specific gap it fills and state why that gap is not better closed by a contribution to Home Manager.

## Conclusion 2: a fixed `/run/opengl-driver` with no env-var wrapping is the right mechanism for containers too

### Disconfirming findings

| # | Claim | Source | Publisher | pub_date | Confidence |
|---|---|---|---|---|---|
| 2.1 | On WSL2 the fixed path alone does not work, even on NixOS. Issue "Hardware acceleration does not work without LD_LIBRARY_PATH hacks" is open since 2024-04-16 with no fix. pierreown (2026-01-26): the WSLg D3D12 driver is an unpatched FHS binary that "fails to locate dependencies (e.g., SSL)". Reports of needing `libedit.so.2` (2024-04-16) and `libssl.so.3` (2024-10-23) on `LD_LIBRARY_PATH`. As late as 2025-09-19: "I still needed to use the LD_LIBRARY_PATH hack unfortunately." | https://github.com/nix-community/NixOS-WSL/issues/454 | nix-community/NixOS-WSL issue tracker | 2024-04-16 to 2026-08-12 | high |
| 2.2 | Same issue: the symlinked directory was unreliable. `/run/opengl-driver/lib` was missing on one system until reboot (2024-08-22), and the reporter says the directory is unreliable after sleep. | https://github.com/nix-community/NixOS-WSL/issues/454 | nix-community/NixOS-WSL issue tracker | 2024-08-22 | medium |
| 2.3 | CDI injection broke for months in a Nix setting. nixpkgs #412324 (opened 2025-05-30, closed 2025-11-16): `podman start` and `distrobox enter` failed in the `nvidia-cdi-hook`; Docker failed with a read-only filesystem error in the create-symlinks hook; mounting `/nix` into the container triggered it. ereslibre (2025-07-20): the JSON from `nvidia-ctk cdi generate` is "not NixOS friendly" and must be post-processed. | https://github.com/NixOS/nixpkgs/issues/412324 | NixOS/nixpkgs issue tracker | 2025-05-30 to 2025-11-16 | high |
| 2.4 | One driver directory cannot serve several nixpkgs revisions. matthuszagh (2024-03-22): the problem "commonly occurs on a NixOS system when an application is from a different version of nixpkgs". ElvishJerricco (2024-09-23): "you can't use packages from nixpkgs that link to a different version of `libgbm`" (a fix was said to be merged upstream in Mesa). | https://discourse.nixos.org/t/help-understanding-the-libgl-abi-problem-and-possible-solutions/42022 and https://discourse.nixos.org/t/opengl-and-vulkan-should-not-be-treated-the-same-way-as-other-libraries/52566 | NixOS Discourse | 2024-03-22; 2024-09-23 | high |
| 2.5 | Binaries not built with `addDriverRunpath` do not see the fixed path. geemili (2024-09-23) reported a Zig Vulkan app that could not find `libvulkan.so` without `NIX_LD_LIBRARY_PATH` and argued that enabling OpenGL "should automatically put it in `LD_LIBRARY_PATH`". The poster later attributed that specific failure to the toolchain. | https://discourse.nixos.org/t/opengl-and-vulkan-should-not-be-treated-the-same-way-as-other-libraries/52566 | NixOS Discourse | 2024-09-23 | medium |
| 2.6 | Populating the path needs root on the host: Home Manager requires `sudo .../non-nixos-gpu-setup` and a `tmpfiles.d` entry because `/run` is volatile. The same manual presents the wrapper route as the one that "needs no root access". | https://nix-community.github.io/home-manager/usage/gpu-non-nixos.html | Home Manager manual | undated | high |
| 2.7 | CDI spec location is not uniform: a Discourse user reported Podman reading `/etc/cdi` and not `/var/run/cdi`; another had to set `VK_DRIVER_FILES` during `nvidia-ctk cdi generate` to get the Vulkan ICD mounted and Vulkan still failed. | discourse.nixos.org threads 65869 and 76821 | NixOS Discourse | not retrieved | low (search snippets only) |

### Evidence that cuts the other way

- The alternative is not well regarded either. SuperSandro2000 (NixOS-WSL maintainer, 2024-08-12): "LD_LIBRARY_PATH is a big foot gun and can easily cause weird and hard to debug loading errors" (2.1). nix-gl-host's README labels global export "DISCOURAGED" and "a major footgun" (1.5). The Home Manager manual says wrapped libraries leak into host programs and cause `GLIBCXX` not-found errors, worse for Vulkan (2.6).
- The CDI breakage in 2.3 was fixed and closed on 2025-11-16.

### Not found

- No retrieved report specific to rootless Podman or a read-only `/run` failing to hold the directory. Not searched as a separate query.
- No retrieved evidence on pip/conda/cargo binaries under Nix beyond 2.5.
- Nothing retrieved comparing nix-ld or FHS environments against the fixed path for GPU apps.

### Strongest counter-argument

WSL2 is a standing, two-and-a-half-year counter-example where the fixed RUNPATH directory is populated and still fails, because the driver that lands in it is a foreign FHS binary whose own dependencies are resolved only through `LD_LIBRARY_PATH`. A single global directory also cannot serve two nixpkgs revisions or any binary lacking the RUNPATH entry, and the CDI route that would inject it has a recent record of months-long breakage in exactly the Nix-in-container case.

### Verdict: should be revised

"No env-var wrapping" cannot be stated as universal: the WSL2 evidence shows a case with no known working configuration without it. The fixed path remains the best-supported default (every source that criticises it criticises `LD_LIBRARY_PATH` harder), so the revision is to scope the rule to native Linux with nixpkgs-built apps, record WSL2, non-RUNPATH binaries and multi-revision use as explicit exceptions or non-goals, and treat custom CDI as fragile, not as an equal option.

## Conclusion 3: reusing host NVIDIA userspace in a Nix process is safe because it needs only an old minimum glibc

### Disconfirming findings

| # | Claim | Source | Publisher | pub_date | Confidence |
|---|---|---|---|---|---|
| 3.1 | glibc is not the only coupling. vcunat (2024-03-24): wrapping-based approaches "would only really work on glibc and maybe libstdc++", and libGL has already failed "because of other libraries". | https://discourse.nixos.org/t/help-understanding-the-libgl-abi-problem-and-possible-solutions/42022 | NixOS Discourse (nixpkgs core contributor) | 2024-03-24 | high |
| 3.2 | A vendor GPU driver taken from the host fails on its non-libc dependencies when loaded by Nix processes: the WSLg D3D12 driver needed `libedit.so.2` (nixpkgs had other sonames) and `libssl.so.3`. This is the D3D12 driver, not NVIDIA's native Linux one, so it is an analogy. | https://github.com/nix-community/NixOS-WSL/issues/454 | nix-community/NixOS-WSL issue tracker | 2024-04-16; 2024-10-23 | high for the fact, medium for relevance |
| 3.3 | The "old minimum glibc" premise has a direction problem. vcunat (2024-03-22): glibc compatibility is "one-way", so the build-time glibc must not be newer than the run-time one. A host driver newer than the process's glibc fails: a `GLIBC_2.34' not found (required by libGLX.so.0)` error is documented in a nixGL fork README, and a similar `GLIBC_2.34' not found` appears in an NVIDIA forum thread about Ollama in Docker. | Discourse 42022 (above); https://github.com/ldunn/nixGL ; https://forums.developer.nvidia.com/t/ollama-on-docker-does-not-finmd-gpu/325543 | NixOS Discourse; GitHub fork; NVIDIA Developer Forums | 2024-03-22; others not retrieved | high for vcunat; low for the two error reports (snippets only, cause not verified) |
| 3.4 | Host libraries leaking across the boundary produce `GLIBCXX` not-found errors; the Home Manager manual documents this for wrapped programs launching host programs and says Vulkan is worse because more libraries are injected. | https://nix-community.github.io/home-manager/usage/gpu-non-nixos.html | Home Manager manual | undated | high (direction is Nix libs into host programs, the mirror case) |
| 3.5 | The tool cited as precedent is not production-grade: nix-gl-host is alpha, NVIDIA-only, tested on two Ubuntu releases, and refuses new driver contributions pending a rewrite. | https://github.com/numtide/nix-gl-host | numtide (GitHub) | undated README | high |
| 3.6 | The other precedent, NVIDIA Container Toolkit, depends on glibc internals to locate host libraries and does not work on musl; NVIDIA's driver binaries require `libc.so.6`. | libnvidia-container issue 234 (mirror), NVIDIA forum threads 219586 and 238565 | NVIDIA / NVIDIA Developer Forums | not retrieved | low (search snippets only) |
| 3.7 | The toolkit's own host-library discovery regressed: "NVIDIA-SMI couldn't find libnvidia-ml.so" after upgrading to 1.17.7, resolved by downgrading to 1.17.6. | https://github.com/NVIDIA/nvidia-container-toolkit/issues/1099 and a discuss.linuxcontainers.org thread | NVIDIA (GitHub); Linux Containers forum | not retrieved | low (search snippets only) |
| 3.8 | The Home Manager module does not use host libraries at all: it builds NVIDIA userspace from nixpkgs at a pinned version. The in-tree solution chose against the host-reuse route. | https://nix-community.github.io/home-manager/usage/gpu-non-nixos.html | Home Manager manual | undated | high for the fact; the motive is my inference |

### Not found

- No retrieved issue showing NVIDIA's native Linux userspace crashing inside a Nix process specifically because of a glibc or libstdc++ mismatch. The nix-gl-host issue list (9 issues) was not opened, so its breakage reports are unread.
- No retrieved evidence about distro-repackaged NVIDIA drivers with altered layouts, or about host `libgbm`, `libwayland` or `libX11` being dragged in. NVIDIA's own minimum-glibc statement was not retrieved, so the premise itself is unverified in this run.
- nixGL issue #203 ("Nvidia 570 Drivers, and Sway Causing GBM Errors", 2025-05-15) and #219 ("wrong when process wrapped by nixgl calls programs from the musl distro", 2026-02-15) exist by title only; bodies unread.

### Strongest counter-argument

"Needs only an old glibc" covers one symbol-version axis and says nothing about the driver's other shared-library dependencies, which is where vcunat says libGL injection has actually failed and where the WSL vendor driver fails today. The cited precedents do not establish safety either: nix-gl-host is a self-described alpha tested on two Ubuntu releases, and the Container Toolkit injects into a container's own FHS userland, a different situation from a Nix process with a store glibc.

### Verdict: should be revised

The word "safe" and the single-cause reasoning are not supported by anything retrieved; the premise about NVIDIA's minimum glibc was not verified, and the retrieved evidence points to non-libc transitive dependencies as the real risk. The direct evidence against is thin (no first-hand NVIDIA-under-Nix crash report was read), so the fallback need not be dropped. Restate it as: host NVIDIA reuse is a last-resort fallback with a closed, tested allow-list of transitive libraries, verified per host, never justified by the glibc-minimum argument alone.

## Source list (fetched)

1. https://nix-community.github.io/home-manager/usage/gpu-non-nixos.html
2. https://discourse.nixos.org/t/confusing-home-manager-behavior-around-targets-genericlinux-gpu-enable/76883
3. https://github.com/nix-community/NixOS-WSL/issues/454
4. https://github.com/numtide/nix-gl-host
5. https://discourse.nixos.org/t/help-understanding-the-libgl-abi-problem-and-possible-solutions/42022
6. https://discourse.nixos.org/t/opengl-and-vulkan-should-not-be-treated-the-same-way-as-other-libraries/52566
7. https://github.com/NixOS/nixpkgs/issues/412324
8. https://github.com/exzombie/non-nixos-gpu
9. https://github.com/nix-community/nixGL/issues
10. https://github.com/nix-community/nixGL/issues/224

Snippet-only sources (not opened, marked low above): discourse.nixos.org threads 65869 and 76821, github.com/ldunn/nixGL, forums.developer.nvidia.com threads 325543, 219586 and 238565, NVIDIA/libnvidia-container issue 234, NVIDIA/nvidia-container-toolkit issue 1099.
