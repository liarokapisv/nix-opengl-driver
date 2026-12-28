---
topic: GPU driver farm options for nixpkgs apps on non-NixOS hosts and containers
type: technical
decision: Which approach nix-opengl-driver should take to make nixpkgs GPU apps work on arbitrary non-NixOS hosts and in containers
preset: deep
created: 2026-12-28T16:39
---

- (decision) Plan approved by user 2026-12-28: Run, deep preset (6 assistants, 12 sources/round, depth up to 3), validation high, shape select, topology breadth-first. Dimensions: (1) Nix-side landscape, (2) containers and CDI, (3) host variety, (4) driver-stack changes since 2025.
- (decision) Requirements (from user conversation and repo rules, not from web): hard gates = no LD_LIBRARY_PATH/env wrapping; never host distro Mesa; NVIDIA userspace only host-sourced exception; serve end users on hosts and developers in containers. Weighted = zero per-app effort; arbitrary hosts; container ergonomics (custom CDI allowed, counted as cost); windowed and offscreen rendering; low maintenance.
- (source) Round 1 digests landed: nix-wrappers-r1-1 (12 sources), nix-farms-r1-2 (11), nvidia-cdi-r1-3 (12), other-ecosystems-r1-4 (11), host-variety-r1-5 (8), driver-stack-r1-6 (12).
- (event) Round 1 turn: Home Manager targets.genericLinux.gpu (landed 2025-11) is a first-party farm builder; reframes the decision as build vs depend vs contribute. Round 2 follows leads: HM module source, NVIDIA ldcache hook in non-FHS containers, WSL2 d3d12, hybrid/GBM file list, NVIDIA lib set and glibc compat, practical container routes; plus version cross-checks and a red-team pass (validation high).
- (source) Round 2 digests landed: nix-farms-r2-1, nvidia-cdi-r2-2, host-variety-r2-3, driver-stack-r2-4, containers-r2-5, redteam-r2-6, verify-r2-7.
- (claim) ref=[2] status=verified class=landscape pub=2026-11 — Home Manager targets.genericLinux.gpu builds a nixpkgs driver directory linked at /run/opengl-driver; NVIDIA version and hash pinned by hand; systemd-tmpfiles only; no container/WSL handling
- (claim) ref=[3] status=verified class=landscape pub=2025-11 — Home Manager GPU module merged 2025-11-09, shipped in release 25.11
- (claim) ref=[1] status=unverified class=landscape pub=2026-11 — Home Manager manual recommends the driver directory over nixGL wrapping
- (claim) ref=[7] status=verified class=ecosystem-health pub=2026-11 — nixGL commit activity is low, no releases
- (claim) ref=[8] status=unverified class=ecosystem-health pub=2026-11 — nixGL maintainer announced handover on 2026-11-04
- (claim) ref=[9] status=verified class=ecosystem-health pub=2024-11 — nix-gl-host last commit 2024-11-21, alpha, proprietary NVIDIA only
- (claim) ref=[11] status=unverified class=ecosystem-health pub=2025-11 — nix-system-graphics has had no code change since 2024-10
- (claim) ref=[18] status=verified class=version-compat pub=2025-05 — Docker enabled CDI by default in 28.2.0 (dockerd reference claim of 28.3.0 overturned)
- (claim) ref=[19] status=unverified class=version-compat pub=2026-06 — Docker 29.2.0 routes --gpus through CDI for NVIDIA and adds rootless CDI dirs
- (claim) ref=[20] status=verified class=version-compat pub=2026-12 — NVIDIA Container Toolkit 1.20.3 current; nvidia-cdi-refresh service since 1.18.0
- (claim) ref=[21] status=unverified class=pattern pub=2026-12 — NVIDIA update-ldcache hook only updates the container linker cache, never /run/opengl-driver
- (claim) ref=[17] status=unverified class=pattern pub=2026-12 — NixOS nvidia-container-toolkit module appends /run/opengl-driver, driver store path and glibc mounts to the CDI spec
- (claim) ref=[32] status=unverified class=failure-report pub=2026-08 — WSL2 Nix GL acceleration works only with LD_LIBRARY_PATH; NixOS-WSL #454 open
- (claim) ref=[34] status=unverified class=pattern pub=2026-12 — nixpkgs libglvnd, vulkan-loader and libva fall back to host manifest/driver directories
- (claim) ref=[5] status=unverified class=failure-report pub=2026-07 — Home Manager #9581: Vulkan segfault from host libGLX_nvidia, open
- (claim) ref=[38] status=verified class=version-compat pub=2025-01 — GBM backend split landed in Mesa 24.3.0
- (claim) ref=[37] status=unverified class=version-compat pub=2025-03 — apps and drivers interoperate only on the same side of Mesa 24.3
- (claim) ref=[39] status=verified class=version-compat pub=2025-08 — Mesa removed Clover in 25.2.0
- (claim) ref=[40] status=verified class=version-compat pub=2025-11 — Mesa removed the VDPAU frontend in 25.3.0
- (claim) ref=[41] status=disputed class=version-compat pub=2026-11 — Mesa 26.3.0 release date (2026-11-04 vs 2026-11-09); 26.3 is the current series (verified)
- (claim) ref=[42] status=verified class=version-compat pub=2026-12 — nixpkgs NVIDIA production pin is 620.85.02; mkDriver and libsOnly exist
- (claim) ref=[43] status=unverified class=version-compat pub=2026-03 — nixpkgs mkDriver output no longer contains EGL external platform libs since commit 78f6ee7b
- (claim) ref=[45] status=unverified class=version-compat pub=2026-12 — NVIDIA 620.85.02 minimum glibc is 2.27
- (claim) ref=[44] status=unverified class=pattern pub=2026-12 — NVIDIA ships sandboxutils-filelist.json listing driver files for container runtimes
- (event) Semantic citation check applied: 21 wording/confidence corrections, none reversing a finding. Notable downgrades: host-library leak via loader fallbacks is inference; HM #9581 root cause unconfirmed; NVIDIA toolkit library dir varies by host; Podman CDI support cited to NVIDIA docs; Mesa 24.3 check is snippet-level. Stopped after round 2 on coverage; thin areas reported as open questions.
- (event) claim status changes: see following claim lines
- (claim) ref=[38] status=unverified class=version-compat pub=2026-01 — GBM backend split landed in Mesa 24.3.0 (snippet-level check only)
- (event) Run complete 2026-12-28: report and HTML briefing written. doc_standards review pass (bmad-review structure, prose) not run.
- (decision) Owner added hard gate 2026-12-28: tool must work for people who do not write per-machine Nix configuration; Home Manager cannot be the delivery vehicle. Option C and Home Manager as-is cut; B stays the pick as a standalone tool; detection is core. Recorded as an addendum in the report.
