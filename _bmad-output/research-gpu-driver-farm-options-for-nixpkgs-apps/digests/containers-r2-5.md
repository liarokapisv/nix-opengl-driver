# Digest: containers-r2-5 — nixpkgs GL/Vulkan apps in containers on non-NixOS hosts

- Run date (accessed for every source): 2026-12-28
- Decision served: how a driver-directory tool (populating `/run/opengl-driver`) should be delivered into containers in late 2026.
- Budget used: 19 tool calls before this write, 12 sources (9 fetched and read, 3 seen only as search-result snippets and marked so).
- Confidence scale: high = primary source read this run; medium = forum report read this run, single reporter; low = search snippet only, page not opened.

## (a) Findings

### F1. Baking the farm into the image is the option the community itself proposes for containers; the systemd-based installer does not run there
- Claim: In a Dec 2026 thread, a user ran a nixpkgs FHS-wrapped Blender in `--privileged` Docker (`debian:bullseye-slim`, later `debian:trixie`) and got EGL failures ("Couldn't find current GLX or EGL context"). Advice given: nixGL ("50/50 if it works"), nix-system-graphics ("creates the `/run/opengl-driver/` paths instead of hackily wrapping the program"), Home Manager's non-NixOS GPU module. For the container case specifically, a replier proposed two routes: mount the host's `/run/opengl-driver/` into the container if the host has one, or reproduce nix-system-graphics' `buildEnv` + tmpfiles logic in the image build, because "`system-manager` needs the host to run `systemd`". On an Ubuntu 24.04 VM, system-manager worked (with `--sudo`) and `glxgears` and `xvfb-run` ran. In Docker, system-manager panicked at tmpfiles activation ("Error forking process: ... NotFound") on both images. The Docker case was left unresolved in the thread.
- Source: https://discourse.nixos.org/t/equivalent-to-hardware-graphics-enable-true-through-nix-package-manager/81570
- Publisher: NixOS Discourse (users michimussato, waffle8946, bitbloxhub, moonpiedumplings)
- pub_date: 2026-12-01 to 2026-12-02
- Confidence: medium (read this run; one reporter; no fix confirmed for Docker)
- Class: failure-report

### F2. nixGL-in-image has no documented working recipe
- Claim: nixGL issue #204 "Bundling NixGL in a Docker image" is open with no replies. The author used `dockerTools.buildImage` with the nixGL overlay; `${pkgs.nixgl}/bin/nixGL` failed because "`pkgs.nixgl` is a set that can't be cast into a string", and without the `Cmd` line "nixGL is not in the `/bin` folder or in the image's `/nix/store`".
- Source: https://github.com/nix-community/nixGL/issues/204
- Publisher: nix-community/nixGL (GitHub issue, author khazaddum)
- pub_date: 2025-06-21; state open and unanswered when read
- Confidence: high for the issue's content and state; it says nothing about whether nixGL can work in an image when packaged correctly
- Class: failure-report

### F3. For NVIDIA in a Nix-built image on Ubuntu, what worked was the host-injected libraries plus `LD_LIBRARY_PATH`, not nixpkgs' NVIDIA userspace
- Claim: A Nix-generated image on an Ubuntu host got "Failed to initialize NVML: Driver/library version mismatch" with nixpkgs' `nvidia-smi`. Diagnosis: "The problem is that you're trying to use the userspace component from Nixpkgs." It worked after dropping nixpkgs' `nvidia_x11` and setting `LD_LIBRARY_PATH=/usr/lib64/` so the libraries injected by the Docker NVIDIA runtime were found. Bind-mounting `/run/opengl-driver` was not tried in the thread.
- Source: https://discourse.nixos.org/t/accessing-gpus-inside-a-nix-generated-docker-container/21122
- Publisher: NixOS Discourse (replies by Atemu)
- pub_date: 2022-08-20 to 2022-08-26 (older than the 2024-2026 window; kept because it is the concrete outcome on record)
- Confidence: medium
- Class: pattern
- Note for the decision: this workaround is the `LD_LIBRARY_PATH`-to-host-path pattern. It shows where the NVIDIA runtime puts libraries (FHS lib dirs in the container), which a farm could link to instead.

### F4. Sharing the Nix store with a container: whole-`/nix` bind mount works, store-only bind mount does not carry the database, and GC roots must be kept in sync
- Claim: Pitfalls named in the thread: (1) mounting only `/nix/store` leaves the container without the validity database ("the database which pathes actually are available lives in `/nix` and not `/nix/store`"); (2) mounting all of `/nix` works "as long as the socket is shared as well"; (3) an image that ships its own store "might have references to store paths that are not available in the bind-mounted store" and its own store is hidden by the mount; (4) "the host needs to keep the GC root and deployed containers in sync"; (5) overlaying a writable store over a read-only one was asked about and got a pointer to the netboot overlayfs setup, with no worked container recipe. Arion's `host-store.nix` module was named as an existing implementation of host-store bind mounts for docker-compose.
- Source: https://discourse.nixos.org/t/sharing-nix-store-between-containers/9733
- Publisher: NixOS Discourse (paralin, NobbZ, zimbatm, colemickens, mickours)
- pub_date: 2020-10-30 to 2021-09-30, last post 2025-02-12
- Confidence: medium (read this run; old, and not GPU-specific)
- Class: pattern

### F5. A `/nix/store` mount in the container can itself break NVIDIA CDI injection; one user's stopgap is mounting selected store paths by hand
- Claim: On a NixOS host, `podman run --device=nvidia.com/gpu=all` worked, but the same flag through distrobox failed at entry with a crun "OCI permission denied" error. The reporter's cause: "The issues arises from `nix/store` being mounted in the nixpkgs distrobox variant." Upstream (non-Nix) distrobox worked. Stopgap: mount the relevant Nix store paths manually at container creation; exact flags not posted. The reporter links nixpkgs issue #412324.
- Source: https://discourse.nixos.org/t/distrobox-nvidia-container/67369
- Publisher: NixOS Discourse (BeatScherrer; no replies)
- pub_date: 2025-07-30
- Confidence: medium (single reporter, NixOS host, not confirmed by others; whether it was fixed since was not checked)
- Class: failure-report

### F6. `distrobox --nvidia` bind-mounts host NVIDIA files into the guest's FHS paths, not into any Nix-visible path
- Claim: In distrobox-init 1.8.2.4, the `--nvidia` block finds files under `/run/host` and bind-mounts each one read-only to the same path with `/run/host` stripped: (1) every non-directory under `/run/host/etc/` whose path contains `nvidia`; (2) under `/run/host/usr/`: `glvnd/egl_vendor.d/10_nvidia.json`, `egl/egl_external_platform.d/10_nvidia_wayland.json` and `15_nvidia_gbm.json`, `vulkan/icd.d/nvidia_icd*.json`, `vulkan/icd.d/nvidia_layers.json`, `vulkan/implicit_layer.d/nvidia_layers.json`, `*nvidia.icd`, `*nvidia.yaml`, `*nvidia.json`, `nvidia/nvoptix.bin`, two Xorg conf files; (3) binaries named `*nvidia*` from host `bin`/`sbin`/`usr/bin`/`usr/sbin`; (4) libraries from `/run/host/usr/lib*/` matching `*lib*nvidia*.so*`, `*nvidia*.so*`, `libcuda*.so*`, `libnvcuvid*`, `libnvoptix*`, remapped to the guest's own layout (`/usr/lib/x86_64-linux-gnu/` if it exists, else `/usr/lib64/`, else `/usr/lib/`; 32-bit to `/usr/lib/i386-linux-gnu/` or `/usr/lib32/`). It first deletes empty `*.so.*` and `*nvidia*` leftovers and the comment says it refreshes the ldconfig cache.
- Source: https://raw.githubusercontent.com/89luca89/distrobox/1.8.2.4/distrobox-init (lines from about 1972)
- Publisher: 89luca89/distrobox (source, tag 1.8.2.4)
- pub_date: tag 1.8.2.4; tag date not retrieved
- Confidence: high for what the script does at this tag. The path `distrobox-init` on branch `main` returned HTTP 404 this run, so the file has moved or been replaced upstream; current-main behaviour is unverified.
- Class: landscape
- Inference (mine, not sourced): a nixpkgs app does not search `/usr/lib*`, so these mounts are not picked up by it as they stand. They do give fixed in-container locations for the host's kernel-locked NVIDIA libraries and ICD/EGL vendor JSON that a farm could link to. The script matches only NVIDIA-named files, so host `libdrm` and similar transitive deps are not mounted by it.

### F7. Toolbx NVIDIA support goes through a host-generated CDI spec
- Claim: A Toolbx announcement (seen as a Lemmy repost) says Toolbx supports the proprietary NVIDIA driver in containers without recreating them, by having the NVIDIA Container Toolkit generate a CDI spec on the host which the Toolbx container entry point consumes.
- Source: https://lemmy.dayl.in/post/313881/2052523
- Publisher: Lemmy repost of a Toolbx announcement
- pub_date: not retrieved; Toolbx release number not retrieved
- Confidence: low (search snippet only; page not opened; secondary)
- Class: landscape

### F8. Software rendering with nixpkgs Mesa and no farm needs two env vars; `xvfb-run` alone failed
- Claim: In a Nix build sandbox (no `/run/opengl-driver`), `xvfb-run -d glxinfo` failed with "Error: couldn't find RGB GLX visual or fbconfig", and pointing `LD_LIBRARY_PATH` at Mesa "doesn't work". What worked: `LIBGL_DRIVERS_PATH=${mesa.drivers}/lib:${mesa.drivers}/lib/dri` and `__EGL_VENDOR_LIBRARY_FILENAMES=${mesa.drivers}/share/glvnd/egl_vendor.d/50_mesa.json`. The poster explained that Mesa's loader otherwise expects `/run/opengl-driver/lib`; with these set Xvfb was not needed for their EGL tests, though some tests still failed. EGL surfaceless is not named in the thread.
- Source: https://discourse.nixos.org/t/test-packages-with-opengl-dependency/40099
- Publisher: NixOS Discourse (pca006132, Atemu)
- pub_date: 2024-02-22 to 2024-02-23
- Confidence: medium. `mesa.drivers` is the attribute name used in the post; whether it still exists in current nixpkgs was not checked.
- Class: pattern
- Bearing on the decision: the same thread states the mechanism the farm relies on (the loader's default search path is `/run/opengl-driver/lib`). No source retrieved this run shows a farm-only (no env var) llvmpipe or lavapipe run inside a container; F1's Ubuntu VM result (`glxgears` and `xvfb-run` working after the paths were created) is the nearest evidence, and it was on a VM, not a container.

### F9. VS Code Dev Containers forwards X11 when `DISPLAY` is set; documented Wayland forwarding is WSL-only
- Claim: Remote release notes 1.75: "When your host machine has the `DISPLAY` environment variable set, we forward the X11 display to the Dev Container." and "when your Windows Subsystem for Linux (WSL) distro has the `WAYLAND_DISPLAY` environment variable set, we forward the Wayland display to the Dev Container. This is currently limited to opening WSL folders in Dev Containers."
- Source: https://raw.githubusercontent.com/microsoft/vscode-docs/main/remote-release-notes/v1_75.md
- Publisher: Microsoft (vscode-docs)
- pub_date: release 1.75 (January 2023)
- Confidence: high for the 1.75 behaviour; not re-confirmed against a 2026 release note
- Class: version-compat

### F10. The current official Dev Containers doc page says nothing about GUI, X11, Wayland, WSLg or GPU
- Claim: The "Developing inside a Container" page contains no text on Wayland, X11, `DISPLAY`, GUI apps, WSLg, `mountWaylandSocket` or GPU.
- Source: https://code.visualstudio.com/docs/devcontainers/containers
- Publisher: Microsoft
- pub_date: page shows 12/15/2026
- Confidence: medium (page read through a summarising fetch; a long page may have been truncated)
- Class: landscape

### F11. A newer Dev Containers setting auto-mounts the `wayland-0` socket on Linux hosts and can misdetect
- Claim: A personal notes page says recent Dev Containers versions add a setting, `dev.containers.mountWaylandSocket`, that tries to detect and mount the `wayland-0` socket; detection failed on a Fedora remix and setting it to `false` removes the automatic mount.
- Source: https://serverhorror.github.io/brain/notes/iyfe99prifkm2956srumpqk
- Publisher: personal notes site (serverhorror)
- pub_date: not retrieved
- Confidence: low (search snippet only; the direct fetch of the site's source file returned 404; no official release note found for the setting)
- Class: version-compat

### F12. The official devcontainer Nix feature installs Nix only; no Nix + GPU/graphics feature was found
- Claim: containers.dev lists `ghcr.io/devcontainers/features/nix:1` (version 1.4.1), which installs the Nix package manager. The search for a feature combining Nix with GPU/OpenGL returned none.
- Source: https://containers.dev/features
- Publisher: Development Containers (containers.dev)
- pub_date: not retrieved
- Confidence: low (search snippet only; the full feature index was not opened, so absence is "not found in one search", not "does not exist")
- Class: landscape

## (b) Leads (not opened; unverified)

- nixpkgs PR #428569 "mesa.llvmpipeHook: fix GLX, add GBM" (staging-next): a setup hook that exports `LIBGL_ALWAYS_SOFTWARE=true` and points `LIBGL_DRIVERS_PATH` at Mesa's `lib/dri`. Seen in a search snippet via mirrors (https://tangled.org/pyrox.dev/nixpkgs/commit/650c5fc6f1dbf982e027bfcf8d8ad642fd9cfafe). Relevant to Q3: it is the in-tree software-rendering path, and it is env-var based.
- nixpkgs issue #412324 (linked from F5): the `/nix/store` mount in the nixpkgs distrobox variant versus NVIDIA CDI. Check its state and whether it is fixed.
- huggingface/text-generation-inference commit f91434e9: changed a Nix-built Docker image to work on non-NixOS because the CUDA shim is at `/run/opengl-driver` on NixOS while other distros mount FHS paths (https://app.semanticdiff.com/gh/huggingface/text-generation-inference/commit/f91434e99b31294ba2bb13ce2de94472028ab3e3). A real-world example of a Nix image coping with NVIDIA-runtime FHS injection.
- NixOS Discourse "Vulkan+Nvidia Container Toolkit - Not detected" (https://discourse.nixos.org/t/vulkan-nvidia-container-toolkit-not-detected/76821): likely 2026, Vulkan in containers.
- NixOS Discourse "Using nvidia-container-runtime with containerd on NixOS" (https://discourse.nixos.org/t/using-nvidia-container-runtime-with-containerd-on-nixos/27865): snippet says a container would need `/run/opengl-driver/lib` "plus targets of the symlinks therein", which is the store-path problem stated from the NixOS side.
- NixOS Discourse threads on restricting or securely sharing the store: https://discourse.nixos.org/t/secure-sharing-of-nix-store-with-containers-and-vms/21087 and https://discourse.nixos.org/t/restricting-nix-store-in-a-mount-namespace/21185. A snippet from this group says bind-mounting each closure path "would quickly exhaust the maximum number of bind mounts" and mentions `nix-store --load-db` for registration; which thread it came from was not confirmed.
- NixOS wiki Docker page mentions nix-snapshotter as a way for Docker/containerd to use the Nix store directly (https://wiki.nixos.org/wiki/Translations:Docker/54/en).
- Arion `host-store.nix` module (named in F4) as an existing host-store bind-mount implementation.
- Universal Blue thread with a GUI devcontainer.json using `--device=/dev/dri`, `--env=WAYLAND_DISPLAY=${localEnv:WAYLAND_DISPLAY}`, `--network=host` (https://universal-blue.discourse.group/t/devcontainer-for-developing-an-application-with-a-gui/4634).
- Cursor forum report that its devcontainer extension omits `DISPLAY` (https://forum.cursor.com/t/devcontainer-extension-misses-display-for-x11-forwarding/155954): editor forks do not all replicate VS Code's forwarding.
- distrobox reports that `--nvidia` hangs or leaves CUDA apps failing: https://github.com/89luca89/distrobox/issues/1589, https://github.com/ublue-os/bluefin/issues/2559. Fix status not checked.
- geospatial-nix.env "OpenGL support" page (https://imincik.github.io/geospatial-nix.env/opengl): a Nix dev-environment project documenting its OpenGL approach.
- Current location of distrobox's init logic on `main` (the old path 404s).

## (c) Not found

- Q1: no report of someone bind-mounting a host-built `/run/opengl-driver` plus its store closure into a container and confirming it worked. It appears only as a suggestion (F1). No relevant issues were retrieved from devenv, nix-community/docker-nixpkgs, NixOS/docker or DeterminateSystems; those trackers were not searched individually within budget.
- Q2: no documented, tested recipe for turning `nix-store -qR` output into `-v` flags, for `podman --mount type=image`, or for an overlay of `/nix/store` in a GPU context. Only the generic pitfalls in F4 and the unconfirmed bind-mount-count remark in the leads.
- Q3: nothing retrieved on lavapipe, Xwayland or weston headless, or EGL surfaceless with nixpkgs Mesa in containers. No evidence either way on windowed llvmpipe through the farm inside a container.
- Q4: nothing retrieved on WSLg's `/mnt/wslg`, on X11 xauth practice, or on security caveats of socket forwarding. No official statement of a recommended practice for 2025-2026 was found; F9 to F11 are all that was retrieved.
- Q5: Toolbx source or release notes were not opened (F7 is snippet-only). No report of a Nix app using distrobox's or Toolbx's NVIDIA mounts.
- Q6: no devcontainer feature or published image providing GPU/graphics for Nix was found.
- "Was it fixed" checks not done for F2 (beyond open and unanswered), F5 and the distrobox hang issues.
