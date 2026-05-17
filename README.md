# nix-opengl-driver

Tool for managing the standalone Nix OpenGL/Vulkan driver symlink farm at
`/run/opengl-driver` on non-NixOS Linux hosts.

> ⚠️ **WARNING:** This project is _still under development_.  
> **Do not use in production!**

## Comparison with alternatives

| Solution | How | Pros | Cons |
|---|---|---|---|
| [**nixGL**](https://github.com/nix-community/nixGL) | env-var wrap (`LD_LIBRARY_PATH`, `LIBGL_DRIVERS_PATH`) per invocation | minimal install | not respected by all apps; doesn't propagate across processes; can pull host libc |
| [**nix-gl-host**](https://github.com/numtide/nix-gl-host) | runtime copy + `patchelf` RUNPATH to a cache dir | works well for NVIDIA | **Mesa explicitly unsupported**; only NVIDIA; complex |
| [**nix-system-graphics**](https://github.com/soupglasses/nix-system-graphics) | declarative via [`system-manager`](https://github.com/numtide/system-manager) | declarative model | requires installing `system-manager`; needs manual config; no auto NVIDIA-version detection |
| **nix-opengl-driver** *(this)* | Nix-expression builder + systemd persistence + auto-detect NVIDIA | declarative & transparent; auto-version-detect; no `LD_LIBRARY_PATH` hacks | systemd-only today; under development |
| [**hostgpu**](../hostgpu/) *(sibling)* | read-only inspection of host GPU userspace | useful for diagnostics, CDI generation | **not a farm builder** — intentionally complementary |

## Overview

Nixpkgs GPU packages have `/run/opengl-driver/lib` baked into their RUNPATH at build time. On NixOS this path is a symlink farm produced by the `hardware.graphics` module; on a non-NixOS host with Nix installed, the path is missing and the apps fail to find their drivers.

`nix-opengl-driver` builds and maintains a Nix-built farm at that path, populated with:

- 64-bit Mesa OpenGL/EGL drivers
- Vulkan loader and ICD JSONs
- OpenCL ICDs (Clover, PoCL)
- VA-API / VDPAU support
- Optional NVIDIA drivers (via `mkDriver` or host bind-mount)

It integrates with systemd to auto-detect at boot the exact NVIDIA driver version in use. Support for other init systems is future work. See [`DESIGN.md`](./DESIGN.md) for the architectural rationale, the libc-ABI invariant that drives the design, and detailed comparisons to the rejected alternatives.

## Usage


```bash
Usage: nix-opengl-driver [OPTIONS] <COMMAND>

Commands:
  status              Show detected vs active driver and last sync info
  driver              Show only the detected (auto- or forced) driver
  code                Print the Nix expression for the symlink farm
  build               Build the symlink farm (prints store path; does not switch)
  sync                Build and switch the active symlink to the newly built farm
  tmpfiles            Print the tmpfiles.d rule for `/run/opengl-driver`
  tmpfiles-install    Install & apply the tmpfiles.d rule (creates `/run/opengl-driver`)
  tmpfiles-uninstall  Remove the tmpfiles.d rule
  service             Print the systemd oneshot service unit to stdout
  service-install     Install & enable the systemd oneshot service
  service-uninstall   Disable & remove the systemd oneshot service
  install             Install both the tmpfiles rule (and apply it) and the on-boot sync service
  uninstall           Uninstall all state, GC-root, tmpfiles rule, and service
  state               Dump the raw JSON state file (or its backup)
  hash-store          Dump the persisted NVIDIA version→hash map
  help                Print this message or the help of the given subcommand(s)

Options:
      --quiet                   Suppress `nix build` progress on stdout (build/sync only;
                                interrogative commands always print their result)
      --force-mesa              Force using the Mesa software stack
      --force-nvidia <VERSION>  Force using NVIDIA with exactly this version
      --resolve-hashes          Resolve real NVIDIA hashes for `code` output
                                (build/sync always resolve regardless of this flag)
  -h, --help                    Print help
  -V, --version                 Print version
```

## See also

- [`DESIGN.md`](./DESIGN.md) — architectural rationale, the libc-ABI invariant, tier classification of GPU userspace, authoritative upstream sources, NixOS `hardware.graphics` mapping, and why we chose this approach over the alternatives.
- [`CONTRIBUTING.md`](./CONTRIBUTING.md) — toolchain, recipe contribution workflow, citation vocabulary for upstream sources, code-quality rules, commit/PR hygiene, and the hard-no list.
- [`CLAUDE.md`](./CLAUDE.md) — short AI entry point: project identity, read-first pointers to `DESIGN.md` and `CONTRIBUTING.md`, and a critical-rules summary covering the libc-ABI failure modes.
- [`../hostgpu`](../hostgpu/) — sibling project. Read-only inventory of host GPU userspace. Useful for diagnostics or future CDI generation; **not** a farm builder.

