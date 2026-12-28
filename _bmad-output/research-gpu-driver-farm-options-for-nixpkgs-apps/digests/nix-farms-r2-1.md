# Digest nix-farms-r2-1: Home Manager `targets.genericLinux.gpu` from primary source

Accessed 2026-12-28 for every source. 20 tool calls, 12 distinct sources. All claims come from pages fetched in this run.
GitHub pages (PRs, issues, commit list) were read through a summarising fetch tool; quotes from them are as that tool returned them and were not checked against the raw HTML. The four source files and the upstream README were read raw with curl and are quoted exactly.

Source keys

- S1 `https://raw.githubusercontent.com/nix-community/home-manager/master/modules/targets/generic-linux/gpu/default.nix`
- S2 `.../gpu/gpu-libs-env.nix` (same base path)
- S3 `.../gpu/setup/default.nix`
- S4 `.../gpu/setup/non-nixos-gpu-setup` and `.../gpu/setup/non-nixos-gpu.conf`
- S5 `https://raw.githubusercontent.com/exzombie/non-nixos-gpu/master/README.md`
- S6 `https://github.com/nix-community/home-manager/commits/master/modules/targets/generic-linux/gpu`
- S7 `https://github.com/nix-community/home-manager/pulls?q=is%3Apr+generic-linux-gpu` and `...pulls?q=is%3Apr+tmpfiles.d+opengl-driver`
- S8 `https://github.com/nix-community/home-manager/issues?q=is%3Aissue+%22opengl-driver%22+OR+%22non-nixos-gpu%22+OR+%22genericLinux.gpu%22`
- S9 `https://github.com/nix-community/home-manager/pull/8057` and `https://github.com/nix-community/home-manager/issues/8033`
- S10 `https://github.com/nix-community/home-manager/pull/9258`, `/pull/8382`, `/pull/8239`
- S11 `https://github.com/nix-community/home-manager/issues/9581`
- S12 `https://nix-community.github.io/home-manager/usage/gpu-non-nixos.html`

Publisher for S1 to S4 and S6 to S12 is the nix-community/home-manager project; S5 is exzombie (Jure Varlec). S1 to S4 are master as of access; the last commit touching the directory is dated 2026-11-09 (S6).

## (a) Findings

### F1. Farm package list
- Claim: the farm is one `buildEnv` named `non-nixos-gpu` with `mesa`, `libglvnd`, `libvdpau-va-gl`; plus `intel-media-driver` only when `system == "x86_64-linux"`; plus, when NVIDIA is enabled, `nvidia_x11`, `nvidia-vaapi-driver`, `egl-wayland`, `egl-wayland2`, `egl-gbm`. Nothing else is listed (no Vulkan loader or layers, no OpenCL ICDs, no `intel-vaapi-driver`, no user-extensible `extraPackages` option).
- Source: S2 (full file read). Last-updated: master, directory last changed 2026-11-09. Confidence: high. Class: landscape.
- Note: the whole env can be replaced, because `drivers` is an `internal` option made overridable by PR #8239 "GPU freedom" (merged 2025-11-30; description "Allows overriding the drivers package") (S1, S10).

### F2. No 32-bit farm
- Claim: nothing in the module builds or links `/run/opengl-driver-32`. The only tmpfiles line is `L+ /run/opengl-driver - - - - @@env@@`, and the env has no `pkgsi686Linux` input.
- Source: S2, S4. Confidence: high (for master at access). Class: landscape. The manual page also does not mention 32-bit (S12).

### F3. How NVIDIA is built, and its options
- Claim: NVIDIA userspace is built from the `.run` file downloaded from download.nvidia.com via `cfg.packages.linuxPackages.nvidiaPackages.mkDriver { version; sha256_64bit = sha256; sha256_aarch64 = sha256; useSettings = false; usePersistenced = false; }` then `.override { libsOnly = true; }`. Options: `nvidia.enable`, `nvidia.version` (regex `[0-9]{3}\.[0-9]{2,3}(\.[0-9]{2,3})?`, description "This version **must** match the version of the driver used by the host OS"), `nvidia.sha256`. Both version and hash are asserted non-null when enabled. No host bind-mount, no detection.
- Source: S1. Confidence: high. Class: version-compat.
- Other module options: `enable` (defaults to `targets.genericLinux.enable && nixGL.packages == null`), `packages` (the nixpkgs set drivers come from, default `pkgs`), `nixStateDirectory` (default `/nix/var/nix`), read-only `setupPackage`, internal `drivers` (S1).

### F4. What the setup script writes
- Claim: `non-nixos-gpu-setup` (shebang `#!/bin/bash`, `set -e`) re-executes itself through `sudo` if not root, then: (1) if an old `/etc/systemd/system/non-nixos-gpu.service` exists, runs `systemctl disable --now`, removes it and its gcroot, and `systemctl daemon-reload`; (2) `ln -sf <store>/lib/tmpfiles.d/non-nixos-gpu.conf /etc/tmpfiles.d/non-nixos-gpu.conf`; (3) `ln -sf /etc/tmpfiles.d/non-nixos-gpu.conf <statedir>/gcroots/non-nixos-gpu.conf`; (4) `systemd-tmpfiles --create non-nixos-gpu.conf`.
- With NVIDIA, the build also appends one tmpfiles line per file in the env's `share/egl/egl_external_platform.d`, linking it to `/etc/egl/egl_external_platform.d/<name>_nix_gpu.json` (S3). So the module writes into the host's `/etc/egl`, not only `/run`.
- Source: S3, S4. Confidence: high. Class: pattern.

### F5. GC rooting
- Claim: the store path is GC-rooted by an indirect chain: `<statedir>/gcroots/non-nixos-gpu.conf` -> `/etc/tmpfiles.d/non-nixos-gpu.conf` -> setup package in the store, which embeds the env path. The script's own comment: "ensure that the store path won't be garbage-collected as long as it's installed".
- Source: S4. Confidence: high. Class: pattern.
- Review history: ambroisie, 2025-11-05, on the gcroots path: "This feels brittle, I wonder if there is a better way of getting the correct path to GC roots." The answer was the `nixStateDirectory` option (S9). Confidence: medium (via summarising tool).

### F6. systemd dependence
- Claim: the script calls `systemd-tmpfiles` unconditionally as its last step under `set -e`, and the boot-time re-creation of `/run/opengl-driver` relies on tmpfiles.d being processed at boot. There is no code path for another init system and no container or WSL handling.
- Source: S4 (code), S12 (manual lists nothing on containers, WSL or non-systemd). Confidence: high for "no alternative path in code"; the runtime consequences below are my inference, not tested.
- Inference (unverified): on a host with no `systemd-tmpfiles` binary, steps 2 and 3 succeed and step 4 fails, leaving the config and gcroot symlinks in place and no `/run/opengl-driver`. In a container that has the binary but no init, the one-off run would create the link but nothing would recreate it on the next container start.
- Class: failure-report (latent).

### F7. Mechanism changed in 2026: systemd service -> tmpfiles.d
- Claim: PR #9258 "gpu: use tmpfiles.d to set up the /run/opengl-driver symlink" (esteve, opened 2026-05-04, merged 2026-05-05) replaced the boot service. Reasons quoted: "I couldn't get the current systemd service to persist across reboots" and "It's also more declarative". Before that, issue #8438 "bug: non-nixos-gpu setup doesn't work on fedora (due to selinux)" was closed 2026-01-08, the same day PR #8443 "put systemd unit in lib/systemd" merged.
- Source: S10, S7, S8. Confidence: medium. Class: failure-report.

### F8. Non-systemd support was attempted and abandoned
- Claim: PR #8382 "generic-linux-gpu: add support for GNU Shepherd" (gs-101, opened 2025-12-22) was closed unmerged 2026-03-17 with "I moved to NixOS now, so I don't think I want to keep working/maintain this." The module maintainer's stated design for other inits (2025-12-22): "My suggestion is to add a new option `serviceManager` which defaults to `"systemd"`." No such option exists in master (S1).
- Source: S10, S9, S1. Confidence: medium. Class: ecosystem-health.

### F9. Origin and status of the upstream project
- Claim: the module is derived from `exzombie/non-nixos-gpu`; the setup package's `meta.homepage` still points there and `meta.maintainers` of the module is `exzombie`. The upstream README now opens with "# DEPRECATED — This functionality is part of Home Manager as of release 25.11 ... up-to-date code is not here".
- Source: S3, S1, S5. Confidence: high. Class: ecosystem-health.

### F10. Use without Home Manager
- Claim: the deprecated upstream flake offers a standalone path: `nix build ... --out-link /run/opengl-driver github:exzombie/non-nixos-gpu#env` (temporary, lost on reboot) and a default `setup` package run with `sudo -i nix run`; NVIDIA is configured by editing `config.json` in a clone. That README still describes the old systemd-service mechanism, so it lags Home Manager.
- Source: S5. Confidence: high. Class: landscape.
- Claim: inside Home Manager, the pieces are exposed as `config.targets.genericLinux.gpu.setupPackage` (read-only) and `.drivers` since PR #8189 (merged 2025-11-24, from feature request #8187). Home Manager's repo publishes no standalone package or flake output for them that I found; `gpu-libs-env.nix` and `setup/default.nix` are ordinary `callPackage` functions with no Home Manager imports, so they could be vendored or called directly, but that is not a documented interface.
- Source: S1, S2, S3, S7, S8. Confidence: high on the files' shape, medium on "no standalone output" (absence, not exhaustively checked). Class: landscape.

### F11. Design discussion: goals, alternatives
- Originating issue #8033 "[New Module Request] GPUs on non-NixOS systems: beyond NixGL" (exzombie, opened 2025-10-20); PR #8057 "init: targets.genericLinux.gpu module" (opened 2025-10-26, merged 2025-11-09 by khaneliman). #8239 is not the originating PR; it is a small follow-up.
- Goal: mimic NixOS so wrapping is not needed. exzombie, 2026-05-14 (on #9258): "The whole point of this feature is to mimic what NixOS does on non-nixos systems so that graphical programs can work."
- Motivation against nixGL (README, S5): `LD_LIBRARY_PATH` injection leaks into host programs launched from wrapped Nix programs; "This problem manifests more often with Vulkan". nixGL is kept because it "does not require root access".
- Alternative raised: Worble, 2025-10-28, uses nix-system-graphics, which "essentially does the same thing, but through system-manager". exzombie, 2025-10-29: "I still think that home manager (and system manager) should have this integrated."
- NVIDIA: the only recorded remarks are the issue footnote "I can just see Nvidia being a pain point" and, on testing, "there's no way downloading a proprietary driver is acceptable for testing" (2025-11-06).
- Source: S9, S10, S5. Confidence: medium. Class: pattern.

### F12. Why NVIDIA auto-detection was not done: not documented
- Claim: neither #8033, #8057, #8239 nor #9258 contains a discussion of auto-detecting the host NVIDIA version, of impurity, or of host bind-mounting. No stated non-goals and no explicitly rejected alternatives were found. Any "impurity" rationale is my supposition, not evidenced.
- Source: S9, S10. Confidence: medium (summaries of the threads; a long thread may have been truncated). Class: landscape.

### F13. 2026 issues touching the module
From the issue search (S8) and PR search (S7); opened dates were mostly not shown, closed dates are:
- #9581 "bug: vulkan segfaults (non-nixos-gpu)" — opened 2026-07-01, OPEN. Fedora 44, RTX 3060, host driver 595.71.05. Crash in `libnvidia-glcore` when the Vulkan loader dlopens the host's `libGLX_nvidia.so.0`. exzombie: "This smells like mixing libraries from the host and from Nix." Restricting `VK_ICD_FILENAMES` to `/run/opengl-driver/share/vulkan/icd.d/` fixed it, but exzombie: "But this might break host programs" and "I'm reluctant to just put that variable into `home.sessionVariables`"; the reporter set it globally and "steam broke", then fell back to wrapping individual programs. No root cause confirmed (S11).
- #9867 "bug: generic-linux-gpu: `non-nixos-gpu-setup` fails with permission error and cannot be found via sudo" — closed 2026-11-09 by PR #9868.
- #9536 "bug: non-nixos-gpu with Nvidia missing `libnvidia-egl-*.so` and Wayland libraries" — closed 2026-06-28 by PR #9551 (backported to release-26.05 as #9572).
- #8871 "`targets.genericLinux.gpu.nvidia.version` regex is too restrictive" — closed 2026-04-07 (PR #8957 merged 2026-03-26).
- #8438 "bug: non-nixos-gpu setup doesn't work on fedora (due to selinux)" — closed 2026-01-08.
- PR #9240 "generic-linux-gpu: don't pass kernel" — merged 2026-05-05.
- 2025, for context: #8168 "Enabling targets.genericLinux.gpu causes Chromium to display an error" (closed 2025-11-16), #8184 "Some recent update broke aarch64-linux" (closed 2025-11-23).
- Confidence: medium (titles and dates via summarising tool). Class: failure-report.
- Not found in that search: any issue titled for NVIDIA version drift after a host driver update, hybrid/PRIME GPUs in this module, containers, WSL, or 32-bit. Non-systemd appears only as PR #8382.

### F14. Version drift is handled only by a warning
- Claim: at `home-manager switch`, activation compares `readlink /run/opengl-driver` with the newly built env and prints "GPU drivers require an update, run sudo <setup>" or the not-yet-set-up message. It compares store paths only; it never reads the host's NVIDIA version. The manual says "The Nvidia driver version must match the host system" and "you must pay attention when upgrading the system and update the home configuration as well."
- Source: S1, S12. Confidence: high. Class: version-compat.

### F15. Hybrid GPUs
- Claim: the gpu module has no PRIME/offload option. The manual documents `prime-offload` and `wrapOffload` only under the nixGL module (`targets.genericLinux.nixGL.prime.installScript`). Enabling both modules emits a warning: "This is an unsupported configuration."
- Source: S1, S12. Confidence: medium (my guessed path `gpu/prime-offload.nix` returned 404; the nixGL directory was not read). Class: landscape.

### F16. Maintenance activity
- Claim: 11 commits to the gpu directory between 2025-11-09 and 2026-11-09 by at least 7 authors; fixes are backported to release branches (25.11, 26.05). All 11 PRs matching `generic-linux-gpu` are closed, none open.
- Source: S6, S7. Confidence: medium. Class: ecosystem-health.

### F17. Auto-detect or installer-upstreaming proposals
- Claim: one web search found no proposal to auto-detect the host NVIDIA version for this module and no PR upstreaming a farm into nixpkgs, Determinate Nix, Lix or nix-installer. Search snippets say nix-system-graphics also requires the NVIDIA version to be set manually. On #9258, "Should this also be upstreamed to NixOs?" was answered "NixOS already does this."
- Source: search result page (snippets only), S10. Confidence: low (single query; absence of evidence). Class: landscape.

## (b) Leads (seen in search results, not opened)

- `https://discourse.nixos.org/t/confusing-home-manager-behavior-around-targets-genericlinux-gpu-enable/76883` — snippet reports an eval error on `gpu.drivers` from `intel-media-driver` meta.platforms.
- `https://discourse.nixos.org/t/equivalent-to-hardware-graphics-enable-true-through-nix-package-manager/81570` — recent thread on doing this without Home Manager.
- `https://discourse.nixos.org/t/nix-system-graphics-seamless-nix-graphics-on-any-linux-distribution/52747` — the system-manager alternative named in #8033.
- `https://svin24.github.io/2025/12/21/graphical-on-non-nixos.html` — user write-up.
- PR #8057 cross-links nixpkgs issues #31189 and #9415 (not opened).
- PR #9240 "don't pass kernel" and #9551 "add EGL support for Nvidia" threads were not opened; they may hold NVIDIA design remarks.
- The nixGL module directory in Home Manager (for `prime-offload`) was not read.
- `mpleune-prattmiller`, 2026-02-06, suggested renaming `nvidia.sha256` to `nvidia.hash` on #8057; not done in master.

## (c) Looked for, not found

- A stated reason why NVIDIA version detection is manual (impurity or otherwise): no statement in #8033, #8057, #8239, #9258.
- Stated non-goals or a rejected-alternatives list: none.
- Any `/run/opengl-driver-32` support: none in source.
- Any issue in 2026 about NVIDIA drift after host updates, containers, WSL, or hybrid GPUs for this module: none in the one issue search run (opened dates were not shown for most results, and the search matched only three phrases).
- A non-systemd code path: none; the Shepherd PR was abandoned.
- A standalone package or flake output in the home-manager repo for the farm or setup script: not found (the repo's `flake.nix` was not read, so this is unconfirmed).
- A proposal to put the farm into nixpkgs, Determinate Nix, Lix or nix-installer: none found in one search.
- The GitHub API and the repo tree page were not reachable from this session (403), so the directory listing was inferred from fetched paths, not enumerated. Files I confirmed: `gpu/default.nix`, `gpu/gpu-libs-env.nix`, `gpu/setup/default.nix`, `gpu/setup/non-nixos-gpu-setup`, `gpu/setup/non-nixos-gpu.conf`.
