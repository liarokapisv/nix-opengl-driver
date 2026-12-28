# Digest: NVIDIA CDI / Container Toolkit and nixpkgs RUNPATH apps (r2-2)

Accessed: 2026-12-28 for every source. All repository files were read raw from the default branch
(`main` / `master`) on that date; commit dates were not retrievable (GitHub API blocked in this
session), so "last-updated" is "branch head at access" unless stated.

Decision served: generate own CDI spec vs post-process NVIDIA's vs assemble a driver directory
inside the container from what NVIDIA's toolkit mounted.

## (a) Findings

### F1. `update-ldcache` runs the HOST ldconfig inside the container root; the container needs no ldconfig and no ld.so.conf
- Claim: The hook takes `--ldconfig-path` (default `/sbin/ldconfig`, usage "Specify the path to the
  ldconfig program") and `--folder` ("a folder to add to /etc/ld.so.conf before updating the ld
  cache"). It copies the host ldconfig into a sealed memfd, masks /proc and /sys, pivots into the
  container root, then execs it as `ldconfig -f /etc/ld.so.conf -C /etc/ld.so.cache`. If
  `/etc/ld.so.conf` is missing it is created with `include /etc/ld.so.conf.d/*.conf`
  (`ensureLdsoconfFile`; source comment: "distroless container images may not" have it). It writes
  `/etc/ld.so.conf.d/00-nvcr-*.conf` (the injected library folders) and `zz-nvcr-*.conf` (the
  container's system search paths, Debian-like or not, detected via `/etc/debian_version`). On
  Alpine it appends to `/etc/ld-musl-<arch>.path` instead.
- Consequence for the decision: everything this hook does targets `/etc/ld.so.cache` and
  `/etc/ld.so.conf.d`. Nothing in it writes to or knows about `/run/opengl-driver`. A side effect
  that still matters: the ldconfig run creates the SONAME symlinks (e.g. `libnvidia-allocator.so.1`)
  in the mounted library folders (stated in a comment in `internal/discover/graphics.go`).
- Sources: https://github.com/NVIDIA/nvidia-container-toolkit/blob/main/cmd/nvidia-cdi-hook/update-ldcache/update-ldcache.go ,
  https://github.com/NVIDIA/nvidia-container-toolkit/blob/main/internal/ldconfig/ldconfig.go
- Publisher: NVIDIA. Date: main at access. Confidence: high (source code read in full). Class: pattern.

### F2. Driver libraries are mounted at the SAME path as on the host (relative to the driver root), files one by one
- Claim: `mounts.Mounts()` sets `HostPath: p, Path: r` where `r = relativeTo(p)`; with driver root
  `/` the container path equals the host path. So on Debian/Ubuntu hosts libraries appear under
  `/usr/lib/x86_64-linux-gnu/…`, on Fedora under `/usr/lib64/…`, on NixOS under
  `/nix/store/…-nvidia-x11-…/lib/…`. Options are `ro,nosuid,nodev,rbind,rprivate`. The `--folder`
  arguments of `update-ldcache` are the unique parent directories of mounted `lib*.so*` files.
- Consequence: the container path of the NVIDIA libs varies by host distro; an in-container
  assembler must discover it (e.g. from `/etc/ld.so.conf.d/00-nvcr-*.conf` or the ld cache), it
  cannot hard-code it.
- Sources: https://github.com/NVIDIA/nvidia-container-toolkit/blob/main/internal/discover/mounts.go ,
  https://github.com/NVIDIA/nvidia-container-toolkit/blob/main/internal/discover/ldconfig.go
- Publisher: NVIDIA. Date: main at access. Confidence: high. Class: pattern.

### F3. Graphics config files are remapped to FIXED standard container paths
- Claim (`internal/discover/graphics.go`): under container root `/usr/share`:
  `glvnd/egl_vendor.d/10_nvidia.json`, `egl/egl_external_platform.d/{15_nvidia_gbm,10_nvidia_wayland,09_nvidia_wayland2,20_nvidia_xcb,20_nvidia_xlib}.json`,
  `nvidia/nvoptix.bin`, `X11/xorg.conf.d/10-nvidia.conf`, `X11/xorg.conf.d/nvidia-drm-outputclass.conf`.
  Under `/etc`: `OpenCL/vendors/nvidia.icd`, `vulkan/icd.d/nvidia_icd.json` (also
  `nvidia_icd.x86_64.json` / `.aarch64.json`), `vulkan/icd.d/nvidia_layers.json`,
  `vulkan/implicit_layer.d/nvidia_layers.json`. Source comment: "mounted at the standard locations
  in the container so that they are discovered by the loaders in the container even if they are
  installed at non-standard locations on the host." X.Org modules (`nvidia_drv.so`,
  `libglxserver_nvidia.so.<ver>`) are mounted at their host paths. EGL platform libs
  (`libnvidia-egl-gbm.so.*.*`, `-wayland`, `-wayland2`, `-xcb`, `-xlib`) are mounted as libraries.
- GBM backend: not a mount. It is a `create-symlinks` hook link
  `<libdir>/gbm/nvidia-drm_gbm.so -> ../libnvidia-allocator.so.1`, created only if that hook is
  enabled.
- Consequence: JSON manifests land in FHS locations (`/etc/vulkan`, `/usr/share/glvnd`), which a
  nixpkgs libglvnd / Vulkan loader does not necessarily search (unverified this run: which dirs the
  nixpkgs loaders search). Any solution has to bridge these too, not only the `.so` files.
- Source: https://github.com/NVIDIA/nvidia-container-toolkit/blob/main/internal/discover/graphics.go ,
  https://github.com/NVIDIA/nvidia-container-toolkit/blob/main/internal/discover/mounts-to-container-path.go
- Publisher: NVIDIA. Date: main at access. Confidence: high. Class: pattern.

### F4. Hook inventory and how to disable hooks
- Claim: hook names are `update-ldcache`, `create-symlinks`, `enable-cuda-compat` ("Added in
  v1.17.5"), `disable-device-node-modification` ("Added in v1.17.8"), `update-application-profile`
  (restricts EGL/Vulkan GPU visibility to mounted GPUs), `apply-cuda-memory-limits`; `all` matches
  every hook. Default hook binary path `/usr/bin/nvidia-cdi-hook`. `create-symlinks` takes
  `--link target::link` and is equivalent to `chroot <root> ln -f -s target link`. Hooks can be
  dropped with `nvidia-ctk cdi generate --disable-hook <name>` or, for JIT-CDI, the
  `nvidia-container-runtime.modes.jit-cdi.nvcdi-disable-hooks` config key. NVIDIA warns that
  disabling a hook "can expose more GPUs to EGL and Vulkan applications than the container requested."
- Sources: https://github.com/NVIDIA/nvidia-container-toolkit/blob/main/internal/discover/hooks.go ,
  https://github.com/NVIDIA/nvidia-container-toolkit/blob/main/cmd/nvidia-cdi-hook/create-symlinks/create-symlinks.go ,
  https://github.com/NVIDIA/cloud-native-docs/blob/main/container-toolkit/cdi-support.md
- Publisher: NVIDIA. Date: main at access. Confidence: high. Class: pattern.

### F5. NVIDIA spec lifecycle: `nvidia-cdi-refresh` writes `/var/run/cdi/nvidia.yaml` since v1.18.0; JIT-CDI writes nothing
- Claim: "As of NVIDIA Container Toolkit v1.18.0, the CDI specification is automatically generated
  and updated by a systemd service called nvidia-cdi-refresh" at `/var/run/cdi/nvidia.yaml`
  (on toolkit install/upgrade, driver install/upgrade, reboot). Known limitations: driver removal
  and MIG reconfiguration are not handled. JIT-CDI mode "does not write a persistent specification
  to /var/run/cdi or /etc/cdi". Generated specs set `NVIDIA_VISIBLE_DEVICES=void`. "Specifications
  generated by v1.20.2 prevent containers in a user namespace from starting."
- Consequence for "post-process NVIDIA's spec": the file is regenerated by a service the tool does
  not own, so an in-place edit is overwritten; a post-processor must write a second spec (own
  vendor/class kind) or hook the refresh. With JIT-CDI (`--runtime=nvidia`, mode auto) there is no
  file to post-process at all.
- Source: https://github.com/NVIDIA/cloud-native-docs/blob/main/container-toolkit/cdi-support.md
  (rendered: https://docs.nvidia.com/datacenter/cloud-native/container-toolkit/latest/cdi-support.html)
- Publisher: NVIDIA. Date: main at access (text mentions v1.20.2). Confidence: high for quotes;
  the "overwritten" consequence is inference. Class: version-compat.

### F6. The NixOS module is the existing precedent for "post-process NVIDIA's spec": it pipes `nvidia-ctk cdi generate` through jq to append mounts
- Claim: `cdi-generate.nix` runs `nvidia-ctk cdi generate --format json … --ldconfig-path
  <nix glibc>/bin/ldconfig --library-search-path <nvidia-driver>/lib --nvidia-cdi-hook-path …`, then
  for each configured mount appends `{hostPath, containerPath, options}` to
  `.containerEdits.mounts` with jq, writing `$RUNTIME_DIRECTORY/nvidia-container-toolkit.json`
  (RuntimeDirectory = `cdi`, i.e. `/run/cdi`). Default mounts added (options `ro,nosuid,nodev,bind`):
  `pkgs.addDriverRunpath.driverLink` -> same path; `${lib.getLib nvidia-driver}` -> same path;
  `${glibc}/lib` and `${glibc}/lib64` -> same paths; with `mount-nvidia-executables` (default
  true): `nvidia-cuda-mps-control`, `nvidia-cuda-mps-server`, `nvidia-debugdump`, `nvidia-powerd`,
  `nvidia-smi` -> `/usr/bin/…`; with `mount-nvidia-docker-1-directories` (default true):
  driver `lib` -> `/usr/local/nvidia/lib` and `/usr/local/nvidia/lib64`.
- Options confirmed: `mounts` (list of hostPath/containerPath/mountOptions), `device-name-strategy`
  (index | uuid | type-index, default index), `discovery-mode` (auto|csv|nvml|wsl), `csv-files`,
  `suppressNvidiaDriverAssertion` ("Useful in WSL where drivers are mounted from Windows"),
  `disable-hooks` (default `[ "create-symlinks" ]`), `enable-hooks`, `extraArgs`, `package`.
  The module also sets `features.cdi = true` for Docker >= 25 and podman `cdi_spec_dirs =
  ["/etc/cdi" "/var/run/cdi"]`, and regenerates via a udev rule on `KERNEL=="nvidia"`.
- Caveats visible in the source: (1) `create-symlinks` is disabled by default, so the
  `gbm/nvidia-drm_gbm.so` link from F3 is not created by the hook on NixOS; (2) the module mounts
  the `/run/opengl-driver` symlink path plus the nvidia driver store path and glibc, not the whole
  closure of the farm (Mesa and other farm members' store paths are not listed); (3) a source
  comment calls the udev-settle wait "terribly broken and essentially no better than a random
  sleep()", citing PR #452645.
- The module's own NixOS test still passes `-v /run/opengl-driver:/run/opengl-driver:ro`
  explicitly next to `--device=nvidia.com/gpu=all`, and references issue NixOS/nixpkgs#319201.
- Sources: https://github.com/NixOS/nixpkgs/blob/master/nixos/modules/services/hardware/nvidia-container-toolkit/default.nix ,
  https://github.com/NixOS/nixpkgs/blob/master/nixos/modules/services/hardware/nvidia-container-toolkit/cdi-generate.nix ,
  https://github.com/NixOS/nixpkgs/blob/master/nixos/tests/nvidia-container-toolkit.nix
- Publisher: NixOS/nixpkgs. Date: master at access. Confidence: high (source read in full; test
  file only grepped). Class: pattern.

### F7. `addDriverRunpath.driverLink` is `/run/opengl-driver` (`-32` suffix on i686)
- Claim: `driverLink = "/run/opengl-driver" + lib.optionalString stdenv.hostPlatform.isi686 "-32";`
  with comment "Named opengl-driver for legacy reasons, but it is the path to hardware drivers
  installed by NixOS". The file now lives at `pkgs/by-name/ad/addDriverRunpath/package.nix`
  (`pkgs/build-support/add-driver-runpath/default.nix` returns 404 on master).
- Source: https://github.com/NixOS/nixpkgs/blob/master/pkgs/by-name/ad/addDriverRunpath/package.nix
- Publisher: NixOS/nixpkgs. Date: master at access. Confidence: high. Class: version-compat.

### F8. Docker: CDI default-on is dated 28.2.0 by the release notes and 28.3.0 by the dockerd reference (the two primary sources disagree)
- Claim: Engine 28 release notes, section "28.2.0": "CDI is now enabled by default.
  [moby/moby#49963]" and "Show discovered CDI devices in docker info." The moby dockerd reference
  says: "CDI is currently only supported for Linux containers and is enabled by default since
  Docker Engine 28.3.0." Default spec dirs `/etc/cdi/` (static) and `/var/run/cdi` (generated);
  configurable with `cdi-spec-dirs` / `--cdi-spec-dir`; disable with `"features": {"cdi": false}`.
- Safe statement: default-on from 28.2.0 per release notes; treat >= 28.3.0 as the conservative floor.
- Sources: https://github.com/docker/docs/blob/main/content/manuals/engine/release-notes/28.md ,
  https://github.com/moby/moby/blob/master/docs/reference/dockerd.md
- Publisher: Docker / Moby. Date: main/master at access. Confidence: high that both texts say
  this; which is right is unresolved. Class: version-compat.

### F9. Docker `--gpus` uses CDI for NVIDIA from 29.2.0; rootless CDI dirs added in 29.2.0
- Claim: Engine 29 release notes, section "29.2.0": "Handle --gpus requests for NVIDIA devices
  using CDI if possible. [moby/moby#50228]" and "Rootless: Consider $XDG_CONFIG_HOME/cdi and
  $XDG_RUNTIME_DIR/cdi when looking for CDI devices. [moby/moby#51624]". Section "29.3.0": "The
  --gpus option now uses CDI-based injection for AMD GPUs. [moby/moby#52048]". 28.3.0: "Add support
  for AMD GPUs in docker run --gpus."
- Consequence: on Docker >= 29.2 a plain `--gpus all` (what devcontainers `hostRequirements.gpu`
  emits, F11) goes through the NVIDIA CDI spec "if possible", so edits in or next to that spec
  become reachable without `--device`. Whether `--gpus` picks up a second, non-NVIDIA-vendor CDI
  kind is not stated (unverified; presumably not).
- Source: https://github.com/docker/docs/blob/main/content/manuals/engine/release-notes/29.md
- Publisher: Docker. Date: main at access. Confidence: high. Class: version-compat.

### F10. Podman: `--device <cdi-name>` since v4.1.0; `--gpus` supports NVIDIA and AMD, falls back to `--device` for vendor choice
- Claim: NVIDIA docs: "In the case of podman … releases as of v4.1.0 include support for
  specifying CDI devices in the --device argument", example
  `podman run --rm --device nvidia.com/gpu=all --security-opt=label=disable ubuntu nvidia-smi -L`
  (note the SELinux label opt-out in the official example). Podman `--gpus` option doc: "ENTRY can
  be all to request all GPUs, or a vendor-specific identifier. Currently, NVIDIA and AMD devices
  are supported. If both … are present, the NVIDIA devices will be preferred, and a CDI device name
  must be specified using the --device flag to request … a specific vendor." Podman `--device` doc,
  rootless: "the new device is bind mounted in the container from the host rather than Podman
  creating it", with SELinux denial possible unless `container_use_devices=true`.
- Sources: https://github.com/containers/podman/blob/main/docs/source/markdown/options/gpus.md ,
  https://github.com/containers/podman/blob/main/docs/source/markdown/options/device.md ,
  NVIDIA cdi-support.md (F5 URL)
- Publisher: containers/podman; NVIDIA. Date: main at access. Confidence: high for quotes; the
  podman `--device` option file itself does not mention CDI in the text retrieved. Class: version-compat.

### F11. devcontainers CLI: `runArgs` are passed through verbatim; `hostRequirements.gpu` adds `--gpus all` only when an `nvidia` Docker runtime is registered
- Claim: `spawnDevContainer` builds `docker run` with `userArgs: userArgs(config.runArgs)`
  (comment: "runArgs can override the options above, the options below override runArgs") and
  `userArgs()` is an identity cast, so `"runArgs": ["--device", "nvidia.com/gpu=all"]` reaches
  docker/podman unchanged. `extraRunArgs`: if `config.hostRequirements?.gpu` and
  `checkDockerSupportForGPU()` is true, push `['--gpus','all']`. That check runs
  `docker info -f '{{.Runtimes.nvidia}}'` and tests for `nvidia-container-runtime`; on error it
  logs "Not every Docker-compatible CLI supports this template (e.g. WSLc, Podman)" and returns
  false; `--gpu-availability all|none` overrides detection. For Compose it injects a
  `deploy.resources.reservations.devices: - capabilities: [gpu]` block instead.
- Consequence: on a CDI-only host (no `nvidia` runtime in `docker info`) and on Podman,
  `hostRequirements.gpu` silently adds nothing unless `--gpu-availability all` is set; explicit
  `runArgs --device <cdi-name>` is the dependable route, and it works for any CDI kind including a
  custom one.
- Sources: https://github.com/devcontainers/cli/blob/main/src/spec-node/singleContainer.ts ,
  https://github.com/devcontainers/cli/blob/main/src/spec-node/utils.ts ,
  https://github.com/devcontainers/cli/blob/main/src/spec-node/dockerCompose.ts
- Publisher: devcontainers (Microsoft). Date: main at access. Confidence: high for the CLI.
  Not verified for VS Code's bundled version, Codespaces or DevPod. Class: pattern.

### F12. Compose: service-level `devices:` accepts CDI names
- Claim: Compose spec: "devices can also rely on the CDI syntax to let the container runtime
  select a device", example `devices: - "vendor1.com/device=gpu"`. `deploy.resources.reservations.devices`
  has `capabilities`, `driver`, `count`, `device_ids`, `options`; no mention of `driver: cdi` was
  found in the spec text retrieved.
- Sources: https://github.com/compose-spec/compose-spec/blob/main/spec.md ,
  https://github.com/compose-spec/compose-spec/blob/main/deploy.md
- Publisher: compose-spec. Date: main at access. Confidence: high for service-level syntax;
  `driver: cdi` + `device_ids` form not confirmed. Class: pattern.

### F13. Failure report: Vulkan in an NVIDIA-CDI container on NixOS, unresolved
- Claim: Discourse post by `digigan`, 2026-04-04, "Vulkan+Nvidia Container Toolkit - Not detected":
  the ICD file is not mounted unless `VK_DRIVER_FILES="/run/opengl-driver/share/vulkan/icd.d/nvidia_icd.x86_64.json"`
  is set when running `nvidia-ctk cdi generate`; even then "Vulkan commands inside the VM still
  cannot find the Nvidia gpu"; "It works fine outside of the container so it seems to be FHS
  related." No replies, no solution at access time.
- Consistent with F3: the toolkit looks for ICD JSON under standard config dirs and the driver
  root, which a NixOS host does not populate.
- Source: https://discourse.nixos.org/t/vulkan-nvidia-container-toolkit-not-detected/76821
- Publisher: NixOS Discourse (community). Date: 2026-04-04. Confidence: medium (single user
  report, read through a summarising fetcher). Class: failure-report.

### Synthesis for the decision (inference from F1–F13, not a sourced claim)
- NVIDIA's toolkit never populates `/run/opengl-driver`; it mounts libs at host paths and makes
  them findable through ld.so.cache, and puts JSON manifests in FHS dirs. A RUNPATH-only app gets
  nothing from it unaided.
- "Post-process NVIDIA's spec" has a working precedent (NixOS module, F6) but depends on owning
  the generator; on non-NixOS hosts `nvidia-cdi-refresh` owns `/var/run/cdi/nvidia.yaml` (F5) and
  JIT-CDI has no file. Editing in place is fragile.
- "Own CDI spec" (separate vendor/class kind in `/etc/cdi`, carrying `/run/opengl-driver` plus
  the needed store paths) composes with NVIDIA's device via two `--device` flags, works in Docker
  >= 28.2/28.3, Podman >= 4.1, Compose `devices:` and devcontainer `runArgs` (F8, F10–F12). Cost:
  users must name the extra device; `--gpus all` / `hostRequirements.gpu` will not pull it in.
- "Assemble inside the container" needs no host-side spec and works with plain `--gpus all`, but
  must discover the per-distro lib dir (F2), recreate links the hooks may or may not have made
  (F3, F4), and bridge the JSON manifests (F3); it also needs write access to `/run` in the container.

## (b) Leads (not followed, budget)
- NixOS/nixpkgs issue #319201 (referenced by the module test) and PR #452645 (CDI generator
  ordering/udev) — read for the upstream view on `/run/opengl-driver` in containers.
- nixpkgs commit "nvidia-container-toolkit: disable create-symlinks hook" (Rafael Fernández López)
  — reason given in search snippet: containers failing to run when mounting NVIDIA libraries.
- moby/moby#49963 vs the 28.3.0 wording in dockerd.md — resolve the 28.2.0/28.3.0 discrepancy.
- moby/moby#50228 — exact conditions for "`--gpus` uses CDI if possible".
- NixOS Discourse threads "Using nvidia-container-runtime with containerd on NixOS" (t/27865) and
  "Nvidia GPU support in Podman and CDI (nvidia-ctk)" (t/36286) — search snippet mentions users
  jq-patching the spec to mount `/run/opengl-driver`; not fetched, so unverified.
- `docs.rs/zlayer-agent …/cdi.rs` — a third-party Rust CDI implementation surfaced by search; relevance unknown.
- https://docs.docker.com/build/building/cdi/ — CDI in BuildKit builds.
- `cmd/nvidia-cdi-hook/README.md` and `pkg/nvcdi` in the toolkit — for a sample generated spec.

## (c) Not found
- A sample generated `nvidia.yaml` (not present in cdi-support.md; tests/issues not searched).
- Any project or blog that writes a custom CDI spec to inject a Nix store closure or a Mesa
  driver directory (one search, no hit). Absence is weak evidence: one query only.
- Any statement about using the nixpkgs NixOS module on non-NixOS hosts.
- What `hostRequirements.gpu` does in VS Code proper, GitHub Codespaces or DevPod (only the
  devcontainers CLI source was read).
- A documented devcontainer.json example with a CDI device.
- `driver: cdi` with `device_ids` under Compose `deploy.resources.reservations.devices`.
- Podman-specific documentation that `--gpus` is implemented via CDI (implied by the `--gpus`
  text, not stated), and rootless caveats beyond SELinux labelling.
- Whether nixpkgs glibc ignores `/etc/ld.so.cache` and which manifest dirs nixpkgs libglvnd /
  vulkan-loader search — not checked this run; the premise in the task brief is taken as given.
- Publication/commit dates for the repository files (API access blocked).
