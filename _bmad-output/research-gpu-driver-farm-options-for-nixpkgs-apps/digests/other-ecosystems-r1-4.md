# Digest: how other ecosystems solve the GPU-userspace-driver problem (r1-4)

Accessed: 2026-12-28 for every source. Web only; no repository files were read.
Budget used: 19 of 20 tool calls, 11 of 12 fetched sources, plus 7 searches.
"Snippet-only" means the claim rests on a search-result summary of the page and the page itself was not fetched; treat those as leads, not as evidence.

## (a) Findings

### 1. Flatpak

| # | Claim | Source | Publisher | pub_date / updated | Conf. | Class |
|---|---|---|---|---|---|---|
| F1 | The NVIDIA GL extension is published per driver version. Versions are listed by hand in `versions.sh` (`DRIVER_VERSIONS`), and `update-data.sh` fetches the drivers from NVIDIA's servers. A 32-bit build is produced alongside and installs separately as `org.freedesktop.Platform.GL32.nvidia-<version>`. The repo shows 814 commits. | https://github.com/flathub/org.freedesktop.Platform.GL.nvidia | Flathub (primary) | no date visible on the page | high for mechanism, unknown freshness | pattern |
| F2 | Flatpak selects the NVIDIA extension by reading the host kernel module version from `/sys/module/nvidia/version`; the userspace libs must be exactly that version. Mesa is a separate extension (`GL.default`) that may differ from the host. | search snippets of https://tingping.github.io/2018/08/26/flatpak-host-extensions.html and https://blogs.igalia.com/vjaquez/digging-further-into-flatpak-with-nvidia/ | maintainer and developer blogs | 2018 and later | low (snippet-only, old) | pattern |
| F3 | In 2026, Fedora users still see "Failed to get OpenGL information" in Flatpak apps after a host NVIDIA driver update. The stated cause: the host package manager and Flatpak do not coordinate, and the matching extension only becomes installable after a reboot, because the running kernel still has the old module loaded. Workaround: reboot, then `flatpak update`. One poster tested this with the RPM Fusion driver on 2026-03-03 and it installed the new 64-bit and 32-bit extensions and removed the old ones. | https://discussion.fedoraproject.org/t/nvidia-flatpak-opengl-error-after-every-driver-update/182187 | Fedora Discussion (community, with a Fedora Quality member) | 2026-03-01 to 2026-04-24 | medium (forum, but recent and tested by a poster) | failure-report |
| F4 | No upstream fix for F3 is mentioned. A Fedora Quality member (Kamil Páral, 2026-04-24) framed it as a consequence of the proprietary driver model, not a bug, and proposed a Quick Docs article. A user-written boot-time systemd service that reconciles the extension with the host driver circulates as a third-party workaround. | same as F3 | Fedora Discussion | 2026-04-24 | medium | ecosystem-health |
| F5 | Adding a new driver version on Flathub triggers an update, and a re-download from NVIDIA, for every other installed version; some users mask old extensions. | search snippet (Flathub Discourse / distro forums) | community | not established | low (snippet-only) | failure-report |

### 2. Distrobox / Toolbx

| # | Claim | Source | Publisher | pub_date / updated | Conf. | Class |
|---|---|---|---|---|---|---|
| D1 | Distrobox's documented position for Intel and AMD: nothing to do; the container installs its own Mesa/DRI drivers. | https://github.com/89luca89/distrobox/blob/main/docs/useful_tips.md | distrobox (primary) | `main` branch, no date visible | high | pattern |
| D2 | Distrobox documents two NVIDIA routes: `distrobox create --nvidia`, or nvidia-container-toolkit on the host plus `--additional-flags "--gpus all"` (Podman) or `"--gpus all --device=nvidia.com/gpu=all"` (Docker). The doc never names CDI and does not explain how `--nvidia` works. | same as D1 | distrobox | `main` branch | high | pattern |
| D3 | `--nvidia` works by bind-mounting host NVIDIA binaries and libraries one by one into the container. Reported breakages: `nvidia-smi` works but applications needing a fuller stack fail (ublue-os/bluefin#2559); `distrobox enter` hangs at "Setting up host's nvidia integration..." (89luca89/distrobox#1589); the flag was reported broken on NixOS 23.11. | search snippets of https://github.com/ublue-os/bluefin/issues/2559, https://github.com/89luca89/distrobox/issues/1589, https://discourse.nixos.org/t/distrobox-nvidia/39551 | issue trackers, NixOS Discourse | 2024–2025 per snippets | low (snippet-only; current open/fixed state not checked) | failure-report |
| D4 | Toolbx consumes the NVIDIA Container Toolkit as a Go dependency and tests against the CDI specification. NVIDIA support landed in 0.0.99.6 and caused two `enter` regressions (with the NVIDIA Persistence Daemon, and with the driver installed but unused), fixed in 0.1.1. Later releases bump the minimum toolkit version for CVEs (1.16.2, 1.17.4, then 1.17.8 in release 0.2 for CVE-2025-23266/23267). Latest version listed is 0.4. | https://raw.githubusercontent.com/containers/toolbox/main/NEWS | Toolbx (primary) | copyright 2024–2026; no per-release dates | high | ecosystem-health |
| D5 | Toolbx NEWS has no entry on Intel/AMD GPU, `/dev/dri`, Wayland or X11. Unverified belief: this is because Toolbx shares the host `/dev` and display sockets by default and relies on Mesa in the container image. | absence in the NEWS file above | Toolbx | — | low | landscape |

### 3. Snap and AppImage

| # | Claim | Source | Publisher | pub_date / updated | Conf. | Class |
|---|---|---|---|---|---|---|
| S1 | `gpu-2404` is a snap content interface. App snaps plug it at `$SNAP/gpu-2404`; a provider snap (default `mesa-2404`, maintained by Canonical) supplies userspace drivers built against the Ubuntu 24.04 ABI. It succeeds `graphics-core22` and was renamed because compute is in scope too. | https://discourse.ubuntu.com/t/the-gpu-2404-snap-interface/44251 | Canonical (primary) | 2024-04-17, last reply 2025-04-22 | high | pattern |
| S2 | The provider contract is an environment wrapper: the provider must ship `bin/gpu-2404-provider-wrapper`, which exports the paths to libraries, drivers and support files, then `exec "$@"`. The consumer runs a cleanup step that deletes from the app snap any library the provider already supplies. | same as S1 | Canonical | same | high | pattern |
| S3 | API scope of the contract: GL, EGL, GLESv1/v2, DRM, GBM, Vulkan, VA-API (DRM, GLX, X11, Wayland variants), VDPAU, plus named X11 and Wayland client libraries. | same as S1 | Canonical | same | high | pattern |
| S4 | `mesa-2404` "supports Nvidia drivers installed on your host system"; the mechanism is not described on the page. | same as S1 | Canonical | same | medium | pattern |
| S5 | Snapcraft's GPU extension covers the core22, core24 and core26 bases, and a `gpu-2604` plug exists. One provider per base is the versioning model. | search snippet of https://documentation.ubuntu.com/snapcraft/stable/reference/extensions/gpu-extension/ | Canonical | not established | low (snippet-only) | landscape |
| S6 | snapd's exposure of host NVIDIA libs has broken on libc mismatch: "version `GLIBC_2.33' not found (required by /var/lib/snapd/lib/gl/libEGL.so.1)" on openSUSE Tumbleweed with NVIDIA. | search-result title of https://bugs.launchpad.net/snapd/+bug/1916745 | Launchpad (snapd) | bug number suggests 2021 | low (title-only; fix state not checked) | failure-report |
| A1 | AppImage's best-practices page says nothing about OpenGL, Mesa, libGL or graphics drivers. Its rule is to bundle everything "not part of all of the base systems" targeted and to build on an old base, because glibc and libstdc++ are taken from the host. | https://docs.appimage.org/reference/best-practices.html | AppImage (primary) | copyright 2018–2022, rev b29179c | high for what the page says | pattern |
| A2 | Unverified belief (not retrieved this run): AppImage tooling keeps libGL and the DRI drivers on an excludelist so that they come from the host. | — | — | — | not evidenced | pattern |

### 4. Intel/AMD GPU in plain containers, permissions, display forwarding

| # | Claim | Source | Publisher | pub_date / updated | Conf. | Class |
|---|---|---|---|---|---|---|
| C1 | Intel publishes a CDI spec generator. `go install github.com/intel/intel-resource-drivers-for-kubernetes/cmd/cdi-specs-generator@gpu-v0.8.0`, then `sudo cdi-specs-generator --naming classic --cdi-dir /etc/cdi gpu` writes `/etc/cdi/intel.com-gpu.yaml`. Use: `docker run --device intel.com/gpu=card1 ...`. Newer tags need extra build dependencies. | https://intel.github.io/intel-device-plugins-for-kubernetes/cmd/gpu_plugin/cdi.html | Intel (primary) | no date on page | high | landscape |
| C2 | The Intel CDI spec carries device nodes only (`/dev/dri/cardN`, `/dev/dri/renderDN`) plus a bind mount of `/dev/dri/by-path`; `cdiVersion: 0.5.0`. It injects no libraries, hooks or environment. Userspace drivers are expected to come from the container image. This is the structural difference from NVIDIA's CDI spec, which injects host libraries. | same as C1 | Intel | same | high | pattern |
| C3 | Intel's stated reason to prefer CDI over the alternatives: `--privileged` exposes every host device, and long `--device` lists are error-prone and miss details such as the `/dev/dri/by-path` symlinks. | same as C1 | Intel | same | high | pattern |
| C4 | AMD ships `amd-ctk cdi generate`, with device names like `amd.com/gpu=0`, in its Instinct (datacenter) container toolkit. Nothing found ties it to `/dev/dri` or to desktop Radeon/Mesa. | search snippet of https://instinct.docs.amd.com/projects/container-toolkit/en/latest/container-runtime/cdi-guide.html | AMD | not established | low (snippet-only) | landscape |
| C5 | Intel's Open Edge Platform packages `intel-cdi-specs-generator-gpu` with udev rules that regenerate specs when GPU VFs appear; docs are versioned 2026.1 and 2026.2. | search snippet of https://docs.openedgeplatform.intel.com/2026.1/edge-ai-suites/ai-suite-federal-and-aerospace/edge-node-infrastructure-blueprint/how-to/configure-cdi.html | Intel | 2026 | low (snippet-only) | ecosystem-health |
| C6 | Rootless Podman and group-owned device nodes: `--group-add video` adds the image's GID, which the user namespace maps to an unrelated host GID, so access fails. `--group-add keep-groups` (annotation `run.oci.keep_original_groups=1`) makes the runtime skip `setgroups`, so the host supplementary groups survive; inside the container they show as `nobody`. It needs crun; runc does not support it. Issue is closed via PR #10194. | https://github.com/containers/podman/issues/10166 | Podman maintainers (primary) | opened 2021-04-28, last comment 2023-08-15 | high for mechanism, medium for currency | pattern |
| C7 | Maintainers' caveat on C6: keeping groups raises container privilege, since an escaped process holds the launching user's host groups. | same as C6 | Podman maintainers | 2021 | high | pattern |
| C8 | Users still report `/dev/dri/renderD128` permission failures in rootless Podman, including the render GID appearing as 65534, with workarounds combining `--group-add keep-groups`, `--userns keep-id` and the SELinux boolean `container_use_devices`. | search snippets (Jellyfin forum, openSUSE forums) | community | not established | low (snippet-only) | failure-report |
| C9 | x11docker's `--gpu` "will work out of the box in most cases with open source drivers on host"; closed-source NVIDIA "need[s] some setup". For display it defaults to a nested or separate X server (nxagent, xpra, Xephyr). `--hostdisplay` shares the host X socket and is documented as allowing "keylogging and remote host control". `--hostwayland` runs apps on the host Wayland compositor. | https://github.com/mviereck/x11docker | x11docker (primary) | latest release v7.8.0, date not shown | high | pattern |
| C10 | x11docker: `--hostdisplay` combined with `--gpu` forces `--ipc=host` and trusted cookies, removing X isolation. The project is maintained in free time and does not intend new features. | same as C9 | x11docker | same | high | ecosystem-health |

### 5. Nix-specific practice

| # | Claim | Source | Publisher | pub_date / updated | Conf. | Class |
|---|---|---|---|---|---|---|
| N1 | The NixOS wiki names three solutions for non-NixOS hosts: nixGL, nix-gl-host, nix-system-graphics. Its table: nixGL covers Mesa (AMD, Intel, nouveau) and proprietary NVIDIA, but Nix programs "must be manually wrapped" and host programs launched from them are "broken"; nix-gl-host covers proprietary NVIDIA only; nix-system-graphics covers Mesa, and for proprietary NVIDIA "must be manually set to match OS driver version". Two table cells could not be read reliably. | https://wiki.nixos.org/wiki/Nixpkgs_with_OpenGL_on_non-NixOS | NixOS wiki (community, official domain) | last edited 2026-06-03 | high | landscape |
| N2 | The wiki page does not mention containers, Docker or CDI, and does not list Home Manager's GPU module. | same as N1 | NixOS wiki | 2026-06-03 | high | landscape |
| N3 | A Discourse thread shows the container gap directly. A user's Nix-built Blender failed with EGL errors on Ubuntu 24 and in privileged Debian containers (no NVIDIA). With nix-system-graphics via system-manager, the Ubuntu VM worked once `--sudo` was passed (`glxgears` from `nixpkgs#mesa-demos` ran). In Docker, activation panicked in tmpfiles ("Error forking process... NotFound"). Unresolved in the thread. | https://discourse.nixos.org/t/equivalent-to-hardware-graphics-enable-true-through-nix-package-manager/81570 | NixOS Discourse (community) | Dec 1–2; year not shown, inferred 2026 from topic id | medium | failure-report |
| N4 | In the same thread, the nix-system-graphics recommender stated that system-manager needs systemd on the host, which containers lack, and proposed two container routes: bind-mount the host's `/run/opengl-driver` into the container, or build the `buildEnv` output and link it into the image layers. | same as N3 | NixOS Discourse | same | medium | pattern |
| N5 | Community sentiment in that thread: nixGL is "50/50 if it works". Home Manager's `targets.genericLinux.gpu` was recommended as creating `/run` paths rather than wrapping, so `nix shell` programs benefit too. | same as N3 | NixOS Discourse | same | medium (opinion) | ecosystem-health |
| N6 | NVIDIA Container Toolkit 1.18.0 added a systemd unit that generates CDI specs automatically; 1.20.1 fixes first-boot generation and matches graphics libraries against the exact installed driver version; the specs now include the OpenCL ICD file and firmware for R615+ drivers. | search snippet of https://docs.nvidia.com/datacenter/cloud-native/container-toolkit/1.20.1/release-notes.html | NVIDIA | not established | low (snippet-only) | version-compat |

### Cross-cutting patterns (synthesis of the rows above)

- P1. Three shapes recur. (i) The runtime ships its own Mesa and fetches an NVIDIA userspace that exactly matches the host kernel module (Flatpak F1–F3; nix-system-graphics N1). (ii) Host NVIDIA libraries are bind-mounted into the foreign runtime (distrobox `--nvidia` D3; NVIDIA CDI N6; snapd S6). (iii) Device nodes only, drivers from the image (Intel CDI C2; distrobox Intel/AMD D1).
- P2. Shape (i) fails on update skew between host driver and runtime copy (F3, F4). Shape (ii) fails on incomplete library sets and on libc mismatch (D3, S6). Shape (iii) has no reported driver-matching failure in what was retrieved; its failures are permissions (C6, C8).
- P3. Every ecosystem treats Mesa and NVIDIA differently. None retrieved uses host distro Mesa inside a foreign runtime.
- P4. Snap is the only one with a written provider contract listing APIs and an entry point (S2, S3). It relies on environment wrapping, which is the opposite of a fixed-path farm.
- P5. No published CDI spec for Intel or AMD carries userspace drivers. A CDI spec that mounts a Nix-built driver farm at `/run/opengl-driver` would be a new artifact, not an adoption of an existing one.

## (b) Leads worth chasing next

1. Home Manager `targets.genericLinux.gpu` and its nixGL module: current docs, how NVIDIA version matching is done, whether it needs systemd. Recommended in N5, missing from the wiki (N2).
2. nix-system-graphics / system-manager in containers: issue trackers for the tmpfiles panic in Docker (N3) and for any non-systemd activation path.
3. The two container routes in N4 (bind-mount host `/run/opengl-driver`; bake the `buildEnv` into image layers): look for anyone who has published either, for example a devcontainer feature or a dockerTools example.
4. NVIDIA Container Toolkit release notes 1.18 to 1.20.x, fetched directly: what the generated CDI spec mounts, whether glibc-sensitive libraries are included, and how the `nvidia-cdi-refresh` unit behaves (N6).
5. Flatpak primary docs on the `org.freedesktop.Platform.GL` extension point (`versions`, `merge-dirs`, `--gl-drivers`, `FLATPAK_GL_DRIVERS`) to firm up F2, plus freedesktop-sdk's Mesa release cadence for the "version lag" question.
6. Current state of distrobox#1589 and bluefin#2559, and the `distrobox-init` source for the exact list of what `--nvidia` mounts (D3).
7. Whether Podman or the CDI project ships any generic `/dev/dri` spec generator; the CDI project's own spec repository was not reached.
8. Snap `mesa-2404` source (github.com/canonical/mesa-2404) for how host NVIDIA libraries are located, and the state of Launchpad bug 1916745 (S4, S6).
9. WSLg's pattern (Mesa d3d12 with `/usr/lib/wsl/lib` mounted from the host) as another "host supplies vendor libs" precedent.
10. AppImage excludelist (pkg2appimage) to confirm or reject A2.

## (c) Looked for and not found

- devenv, Determinate Systems, or nixpkgs `dockerTools` guidance on GL in containers: one search, nothing surfaced. Not established either way.
- Any devcontainer feature or published image pattern for Nix-built GL apps: nothing surfaced.
- A CDI spec or generator for desktop AMD Radeon (Mesa): nothing surfaced; only the AMD Instinct toolkit (C4).
- Flatpak hybrid-GPU pain points and Mesa version-lag reports from 2025–2026: not retrieved. F3 and F4 cover NVIDIA update skew only.
- Flatpak VAAPI extension details (`org.freedesktop.Platform.VAAPI.Intel` and similar): not retrieved.
- An authoritative, dated statement of how Flatpak matches the NVIDIA extension to the kernel module: only old blog snippets (F2).
- Toolbx documentation of Intel/AMD or display-socket handling: absent from NEWS (D5); the docs were not fetched.
- WSLg and plain Wayland-socket bind-mount practice: not retrieved this run; x11docker's README (C9) is the only display-forwarding evidence.
- Release dates for Toolbx 0.2–0.4, x11docker v7.8.0 and the last commit of the Flathub NVIDIA repo: the fetched pages did not show them, so the freshness bar for those is unmet.
- Whether the failure reports in D3, C8 and S6 have since been fixed: not checked.
