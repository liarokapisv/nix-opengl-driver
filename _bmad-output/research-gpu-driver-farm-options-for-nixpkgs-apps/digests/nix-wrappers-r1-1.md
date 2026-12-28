# Digest: runtime-wrapper approaches (nixGL, nix-gl-host, newer wrappers, user reports)

Run: nix-wrappers-r1-1. Accessed: 2026-12-28 for every source. Budget used: 12 distinct sources, 19 tool calls.
All page contents were read through a fetch-and-summarise tool, so quotations are as that tool relayed them; dates are as the pages displayed them.

## (a) Findings

### nixGL (nix-community/nixGL)

1. **Claim:** nixGL is a per-invocation wrapper (`nixGL <program>`); variants are `auto.nixGLDefault` (tries NVIDIA, falls back to Mesa), `auto.nixGLNvidia`, `auto.nixGLNvidiaBumblebee`, `nixGLIntel` (Mesa), plus `auto.nixVulkanNvidia` / `nixVulkanIntel`. README self-describes as "badly tested" because hardware-dependent testing cannot run in CI, and says AMD proprietary drivers may not work.
   - Source: https://github.com/nix-community/nixGL — publisher: nix-community (README) — last commit 2026-11-04 — confidence: high — class: pattern

2. **Claim:** NVIDIA support depends on auto-detecting the host driver version by reading `/proc/driver/nvidia/version` at evaluation time; this needs `--impure` under flakes, and the fallback is passing `nvidiaVersion` by hand. A "GLIBC_2.34 not found" error is documented as the symptom of a nixpkgs mismatch between nixGL and the wrapped program, so the user must pin nixGL's nixpkgs to the app's.
   - Source: https://github.com/nix-community/nixGL — nix-community (README) — last commit 2026-11-04 — confidence: high — class: failure-report

3. **Claim:** Commit activity is very low. Between 2024-04-19 and 2026-11-04 the main branch got about ten commits: one functional fix (2025-01-06 "set `GBM_BACKENDS_PATH`"), nixpkgs-rename chores (2025-07-14 "mesa.drivers -> mesa", 2026-10-28 "use pcre2grep instead of pcregrep"), flake/CI/licence updates. No commits at all between 2025-11-02 and 2026-10-28. 183 commits total, no releases or tags.
   - Source: https://github.com/nix-community/nixGL/commits/main/ — GitHub commit log — 2026-11-04 — confidence: high — class: ecosystem-health

4. **Claim:** The original maintainer has stepped back. In issue #224 "Status of project" (opened 2026-06-05), guibou wrote on 2026-11-04 that they no longer use nixGL, have no NVIDIA or AMD hardware, are burnt out, and that no maintainer volunteered after the move to nix-community; they offered maintainer rights to volunteers. Two people (catouc, happy-dude) offered on 2026-11-05/06. Whether rights were actually granted is not shown.
   - Source: https://github.com/nix-community/nixGL/issues/224 — maintainer's own statement — 2026-11-06 — confidence: high — class: ecosystem-health

5. **Claim:** 79 open issues and 22 open PRs. The largest open theme is NVIDIA version detection / driver download breaking on each new driver series: #220 "Version auto detection failing with 595.71.05 and 610.43.02 (current nvidia-open-dkms on arch)" (2026-05-01), #217 "…failing with 590.48.01" (2026-01-04), #199 build fails on open kernel module 570.124.04 (2025-03), #194/#170/#124 download 404/200 errors. None of these shows as closed.
   - Source: https://github.com/nix-community/nixGL/issues?q=is%3Aissue+is%3Aopen+sort%3Aupdated-desc — GitHub issue tracker — updated to 2026-11-07 — confidence: high (titles), medium (that each is still unfixed in main; only titles and open state were read) — class: failure-report

6. **Claim:** Other open themes: nixpkgs churn breaking installation (#228, 2026-10-31, `pcre` removed as EOL; the pcre2grep commit of 2026-11-04 appears to address it but the issue was still listed open on 2026-11-07); Wayland/GBM (#203 NVIDIA 570 + Sway GBM errors, 2025-05); wrapped process calling non-Nix programs (#219 musl distro, 2026-02); ARM (#215 DGX Spark, 2025-12; #202 Asahi); offload wrappers (#212); container use (#204 "Bundling NixGL in a Docker image", 2025-06, no replies shown); the oldest and most-commented asks are about not having to wrap by hand (#44 from 2020, #114 Home Manager with 38 comments, #140, #188).
   - Source: same issue list as 5 — updated to 2026-11-07 — confidence: high (titles), low (root causes, not read) — class: failure-report

### nix-gl-host (numtide/nix-gl-host)

7. **Claim:** nix-gl-host (`nixglhost <program>`) scans the host for driver libraries and exposes them to the Nix-built binary. Its support matrix covers only proprietary NVIDIA (GLX, EGL, CUDA yes; OpenCL no). Mesa, Nouveau and proprietary AMD are marked unsupported for every API; Intel is not listed. Tested on Ubuntu 20.04 and 22.04 only. Printing an `LD_LIBRARY_PATH` is offered but labelled "DISCOURAGED" and "a major footgun".
   - Source: https://github.com/numtide/nix-gl-host — numtide (README) — last commit 2024-11-21 — confidence: high — class: version-compat

8. **Claim:** Status is "alpha"; the README says "The code needs to be cleaned up and rewritten before scaling to more drivers" and "we won't accept new driver contributions at this time". So Mesa/Intel/AMD support is not on offer and is not being accepted from outside.
   - Source: https://github.com/numtide/nix-gl-host — numtide (README) — 2024-11-21 — confidence: high — class: ecosystem-health

9. **Claim:** The last commit on main is 2024-11-21 (a driver-directory fix); the previous burst was 2024-10 (WSL 2 and NixOS driver search, libnvidia-ml). No commit in 2025 or 2026. 62 commits, 9 open issues, 5 open PRs, no releases, not archived, no deprecation notice. It is dormant, not formally superseded.
   - Source: https://github.com/numtide/nix-gl-host/commits/main/ — GitHub commit log — 2024-11-21 — confidence: high — class: ecosystem-health

10. **Claim:** The NixOS wiki comparison confirms nix-gl-host as NVIDIA-proprietary only, lists nixGL as supporting AMD/Intel Mesa, nouveau and NVIDIA proprietary, and lists a third, non-wrapper option, nix-system-graphics, as supporting Mesa fully and NVIDIA proprietary with the caveat "Must be manually set to match OS driver version". The table also carries "Must be manually wrapped" and "Broken" (host programs launched from a nix program) entries; the column each belongs to could not be read reliably, but they match what the Home Manager manual says about nixGL (finding 11).
    - Source: https://wiki.nixos.org/wiki/Nixpkgs_with_OpenGL_on_non-NixOS — NixOS community wiki — last edited 2026-06-03 — confidence: medium (community wiki; partial table extraction) — class: landscape

### Wrapper failure modes, as stated by a downstream integrator

11. **Claim:** The Home Manager manual documents the wrapper failure mode directly: nixGL wrapping "can cause issues when a wrapped program from Nixpkgs executes a program from the host"; injected libraries are inherited by child processes (its example: Firefox launching a host PDF viewer), version mismatches then break the host program, and Vulkan is hit harder than OpenGL because more libraries are injected. NVIDIA wrappers under flakes need `home-manager switch --impure`.
    - Source: https://nix-community.github.io/home-manager/usage/gpu-non-nixos.html — Home Manager project manual — live manual, no page date — confidence: high — class: failure-report

12. **Claim:** Home Manager now treats the wrapper as the secondary route. Its `targets.genericLinux.gpu` module builds a driver set from nixpkgs and asks the user to run `non-nixos-gpu-setup` once with sudo, which installs a `tmpfiles.d` entry relinking `/run/opengl-driver` on each boot. It is enabled automatically with `targets.genericLinux.enable` unless nixGL is configured. For NVIDIA the user supplies the exact host driver version and a sha256, and "The Nvidia driver version **must** match the host system", to be updated by hand after each host driver upgrade. nixGL is kept as the no-root option.
    - Source: https://nix-community.github.io/home-manager/usage/gpu-non-nixos.html — Home Manager project manual — live manual — confidence: high — class: landscape

### Newer wrapper-style projects

13. **Claim:** The only newer wrapper found is mihnea-s/gfx-wrap ("Graphics wrapper for Nix on non-NixOS systems", "Inspired by" nixGL): `gfx.wrap <pkg>` / `gfx-run`, covers Intel and NVIDIA for OpenGL, OpenCL, Vulkan, VA-API/VDPAU (NVIDIA partial), CUDA; AMD and nouveau unsupported. It has 4 commits, 0 stars, no dated activity visible. It is a personal experiment, not an ecosystem option.
    - Source: https://github.com/mihnea-s/gfx-wrap — individual author — commit date not shown — confidence: medium (facts), high (that it is immature) — class: landscape

14. **Claim:** A targeted search for wrapper or loader-level tools built on nix-ld, LD_AUDIT, bubblewrap/FHS or a patched loader for this problem returned none. What surfaced instead were farm-style projects: exzombie/non-nixos-gpu (archived by its owner 2025-11-17; search-result snippet only, repo not opened; it appears to be the origin of Home Manager's `non-nixos-gpu-setup`), nix-system-graphics, and the Home Manager module.
    - Source: web search results 2026-12-28 (snippets for https://github.com/exzombie/non-nixos-gpu) — aggregator view — confidence: low (absence of evidence from one search; snippet-only) — class: landscape

### What users report (2025-2026)

15. **Claim:** In a December 2026 Discourse help thread (unpatched Blender in `buildFHSEnv`/bwrap on a Debian render farm, Ubuntu 24 VM and a privileged debian container; `EGL_BAD_PARAMETER`), a responder rated nixGL "50/50 if it works"; the other two responders recommended farm approaches (nix-system-graphics, Home Manager GPU module) over wrapping. An FHS/bubblewrap environment by itself did not solve driver discovery.
    - Source: https://discourse.nixos.org/t/equivalent-to-hardware-graphics-enable-true-through-nix-package-manager/81570 — NixOS Discourse users — 2026-12-01/02 — confidence: medium (three forum users, one thread) — class: failure-report

16. **Claim:** In the same thread the farm route worked on an Ubuntu 24.04 VM (system-manager with `--sudo`, glxgears and xvfb-run confirmed) but failed inside Debian bullseye-slim and trixie containers: system-manager panicked at tmpfiles activation, and a responder noted system-manager needs systemd, which containers usually lack. Suggested workarounds were bind-mounting the host's `/run/opengl-driver` into the container or reproducing the `buildEnv` + link logic in the image build. The thread ends with the container case unresolved.
    - Source: https://discourse.nixos.org/t/equivalent-to-hardware-graphics-enable-true-through-nix-package-manager/81570 — NixOS Discourse users — 2026-12-02 — confidence: medium — class: failure-report

17. **Claim:** A December 2025 how-to for non-NixOS desktops uses only the Home Manager GPU module (`targets.genericLinux.gpu.enable` plus the one-time setup service) and does not mention nixGL. It requires systemd, covers no NVIDIA setup ("significantly more involved"), and the author had no NVIDIA machine.
    - Source: https://svin24.github.io/2025/12/21/graphical-on-non-nixos.html — personal blog — 2025-12-21 — confidence: low-medium (single blog) — class: pattern

18. **Claim:** The Home Manager GPU module has had at least one evaluation bug on aarch64 (`intel-media-driver` pulled into the driver set, `meta.platforms` mismatch), reported 2026-04-07; the reporter traced it to a stale flake input "that exposed a legitimate bug". Fix status not stated.
    - Source: https://discourse.nixos.org/t/confusing-home-manager-behavior-around-targets-genericlinux-gpu-enable/76883 — NixOS Discourse user — 2026-04-07 — confidence: low (one report, cause not detailed) — class: failure-report

### Cross-cutting reading (inference from the findings above, not a sourced claim)

- Both wrapper projects are weakly maintained (nixGL: maintainer handover in progress since 2026-11; nix-gl-host: no commits for 25 months). The integrator with the most users (Home Manager) and forum responders have moved to the `/run/opengl-driver` farm as the default and keep wrappers only for the no-root case.
- The pain that remains on the farm side is the same in every source: NVIDIA version must match the host and is kept in sync by hand; setup assumes root and systemd; containers are not served.

## (b) Leads worth chasing next

1. nixGL after the handover: did catouc/happy-dude get rights, and were PR #226 and the 590/595/610 detection fixes merged? (https://github.com/nix-community/nixGL/pulls, issue #224)
2. nixGL #204 "Bundling NixGL in a Docker image" and #219 (musl child processes): read the bodies for concrete container and child-process failure detail.
3. nix-gl-host open issues and the 5 open PRs: any Mesa or glibc-conflict discussion, any maintainer statement on future. Not read this run.
4. soupglasses/nix-system-graphics and numtide/system-manager: activity, NVIDIA version handling, the systemd requirement and the container panic reported on 2026-12-02.
5. Home Manager `targets.genericLinux.gpu` source and history: when it landed, how `non-nixos-gpu-setup` works without systemd, relation to the archived exzombie/non-nixos-gpu.
6. Discourse 60557 "Home Manager and graphic drivers on non-NixOS desktop", 64960 "Running GUI applications on non-NixOS", 42486 "GUI apps from nixpkgs on non-NixOS (nixGL)": surfaced in search, not read.
7. Discourse 73198 "Can we solve the nvidia situation?" (PlanetNix 2026 submission mentioned): may cover version-matching approaches.
8. picnoir's post "The Nix, OpenGL and Ubuntu Integration Nightmare" (alternativebit.fr): design rationale for nix-gl-host's host-library approach and its libc hazards; surfaced, not read.

## (c) Looked for, not found

- Any wrapper or loader-level tool for this problem using nix-ld, LD_AUDIT, bubblewrap/FHS or a patched loader, from 2024 onward. One extended search returned none; this is weak evidence of absence.
- Reddit r/NixOS retrospectives from 2025-2026. None surfaced in the searches run; Reddit was not queried directly.
- A deprecation, archive or "superseded by" notice on nix-gl-host. None exists on the repo page.
- Evidence that nix-gl-host gained Mesa/Intel/AMD support. The README and the wiki (edited 2026-06-03) both say no. An older snapshot on the author's own git host shows a checklist with Mesa entries, which reads as a to-do list, not support.
- Release or tag history for either project. Neither publishes releases.
- A first-hand, dated 2025-2026 report of libc/GLIBC_PRIVATE crashes caused by nixGL or nix-gl-host. Only the nixGL README's GLIBC_2.34 mismatch note and the Home Manager manual's general statement on inherited libraries were found.
- nixGL commit or issue text on VA-API or OpenCL specifically. Only #211 (libvdpau-va-gl compile error, 2025-10) surfaced by title.
- Confirmation of which wiki table column the "Broken" and "Must be manually wrapped" cells belong to.
