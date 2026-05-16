# Contributing

## Toolchain and environment

- Rust pinned via `rust-toolchain.toml` (read it for the exact channel).
- `nix develop` (or `direnv allow`) for the dev shell — this is the only
  supported way to get a build environment. The flake provides Cargo,
  rustc, clippy, rust-analyzer, plus `nix` itself for `nix build`
  invocations from inside the binary.
- Never use `nix-shell -p <pkg>` or system packages. Stay inside the flake.
- Linux only; `x86_64-linux` is the supported target (`aarch64-linux`
  may work but is unverified).

## Read first

Before touching the recipe, the templates (until they're removed), or
the detection module, read [`DESIGN.md`](./DESIGN.md). It is the
authoritative source for the architectural rationale, the libc-ABI
invariant, the tier classification of GPU userspace, the NixOS
`hardware.graphics` mapping table, the authoritative upstream sources
(NVCT, nix-gl-host, nixGL, NixOS module, Mesa upstream), the
architecture invariants, the farm output layout, the codebase layout
target, and the out-of-scope list. If a proposed change violates
anything in it, the discussion happens in the PR before any code lands.

[`CLAUDE.md`](./CLAUDE.md) is a short AI entry point that points at this
file and `DESIGN.md`; it does not carry its own rules.

## Adding a package to the recipe

The most common contribution is adding a package to what the Nix
expression includes in the farm. Rules:

1. **Cite an authoritative source.** Every package added must trace to
   at least one of:
   - NixOS `hardware.graphics.extraPackages` defaults (the canonical
     "what belongs in `/run/opengl-driver`" set).
   - NVIDIA Container Toolkit's mount list (`internal/lookup/` and
     `internal/discover/graphics.go`).
   - `nix-gl-host`'s known-good library set (NVIDIA only).
   - Mesa upstream source documentation.
2. **Verify the derivation.** Use `nix-locate <basename>` or
   `nix path-info -r <derivation>` to confirm the package actually
   provides what you claim it does. Don't rely on the package name.
3. **Cite the derivation + option path in the commit message** —
   e.g. `"mesa.opencl from hardware.graphics.extraPackages — provides
   Clover OpenCL for older AMD/Nouveau"`.
4. **Make it conditional when sensible.** If a package is only useful
   when a specific GPU vendor or kernel module is present (e.g.
   `rocmPackages.clr.icd` for AMD GPUs), gate it on detection rather
   than always including it.
5. **Add (or update) a knowledge-base stub.** If the component is not
   yet in [`docs/stack/components/`](./docs/stack/components/), add a
   YAML stub for it as part of the same PR, following the schema at
   [`docs/stack/components/_schema.md`](./docs/stack/components/_schema.md).
   Link the new stub from the component table in
   [`docs/stack/INDEX.md`](./docs/stack/INDEX.md) and from whichever
   layer page introduces it (`01-dispatch.md`, `02-mesa.md`,
   `04-video.md`, etc.). If the component already has a stub but the
   change touches its sourcing, sonames, manifests, or runtime deps,
   update those fields too — stale stubs are worse than missing ones.

PRs without provenance citations or without the corresponding YAML
stub will be returned for revision.

### Vocabulary for citing provenance

Use these labels in commit messages and code comments to keep
attestations consistent (carried over from the hostgpu workspace):

| Label | Meaning |
|---|---|
| **NVCT** | NVIDIA Container Toolkit (`github.com/NVIDIA/nvidia-container-toolkit`) — `internal/lookup/` and `internal/discover/`. Primary source for "what NVIDIA artifacts go where". |
| **NixGlHost** | `numtide/nix-gl-host` `src/nixglhost.py` library list and search paths. NVIDIA-only. |
| **NixGL** | `nix-community/nixGL` env-var wrapper. Useful as reference for which env vars apps consult and which packages nixpkgs uses for Mesa. |
| **NixosGraphics** | NixOS `nixos/modules/hardware/graphics.nix` (formerly `opengl.nix`). `hardware.graphics.extraPackages` defaults are the canonical farm content. |
| **MesaUpstream** | Mesa source / documentation at `gitlab.freedesktop.org/mesa/mesa`. |
| **KhronosVulkanSpec** | Vulkan loader spec §3 (driver discovery) and §6 (layer manifest). |
| **KhronosOpenclSpec** | OpenCL ICD spec. |
| **LibglvndSpec** | libglvnd EGL ICD enumeration (`src/EGL/icd_enumeration.md`). |
| **Empirical** | Observed in production / on real hosts but not codified by any upstream tool. Use sparingly; entries with only this label warrant extra review. |

### NixOS provenance verification

Before claiming a package belongs in the recipe, verify it's reachable
from NixOS's standard module options:

1. **Locate the derivation** — `nix-locate <basename>` (from
   `nix-index`) shows what package provides a file.
2. **Confirm it's in a standard option path** — one of:
   - `hardware.graphics.package` (defaults to `pkgs.mesa`).
   - `hardware.graphics.extraPackages` (commonly:
     `intel-media-driver`, `vaapiVdpau`, `libvdpau-va-gl`,
     `rocmPackages.clr.icd`, `intel-compute-runtime`).
   - `hardware.nvidia.package` (defaults to
     `linuxPackages.nvidiaPackages.stable`).
3. **Cite both** the derivation name AND the option path in the commit
   message.

Packages that don't fit this pattern get an `Empirical` attestation
and a comment explaining why they're still included.

## Adding NVIDIA driver-version support

When the host advertises a new NVIDIA driver version, the
`hash_store.rs` cache map needs to learn the sha256 for that version's
`mkDriver` invocation. There's a two-phase Nix run inside `build.rs`
that does this automatically — see `resolve_hash`. Don't hand-add
entries to the cache; let the tool resolve them.

If a version isn't available in nixpkgs's `nvidiaPackages.mkDriver`
table at all, the future `NvidiaSource::HostBindMount` path
(separate work item) is the fallback. Do **not** add custom builds
from `.run` installers; that's out of scope.

## Adding host detection

`src/detect.rs` is the only module that reads from the live host. It
returns a structured summary describing what GPU userspace the host
*needs*, not what's *installed* — those are different things, and
conflating them is what got the hostgpu workspace into trouble (see
`DESIGN.md`).

Rules:

1. **Read only what's needed for decision-making.** New detection
   fields must trace to a recipe branch they enable/disable.
2. **No host distro library inspection.** We never load, dlopen, or
   even read host library files. NVIDIA driver version comes from
   `/proc/driver/nvidia/version`. GPU presence comes from
   `/dev/dri/card*` and `/sys/class/drm/<card>/device/vendor` (PCI
   vendor IDs).
3. **No environment variable reading.** The detection must be
   reproducible across different shells. Env vars belong to consumers
   of the resulting farm, not to our detection.

## Code quality requirements

- `#![forbid(unsafe_code)]` — zero exceptions.
- No `.unwrap()`, `.expect()`, `panic!()` in non-test code.
- No `[]` slice indexing — use `.get()` or pattern matching.
- `#[non_exhaustive]` on every new public struct and enum — forward-
  compatibility hygiene.
- `thiserror`-derived error types so callers can match variants.
- No new dependencies without justification in the PR (purpose,
  alternative considered, release cadence, reverse-dep count).

## Lint profile

Workspace uses the
[epage/_rust](https://github.com/epage/_rust/blob/main/Cargo.toml)
clippy profile plus four `deny` lints: `unwrap_used`, `expect_used`,
`panic`, `indexing_slicing`. Run `cargo clippy --all-targets` before
opening a PR.

Format with `nixpkgs-fmt` for `*.nix` files, `rustfmt` for Rust
(`cargo fmt`).

## Commit and PR hygiene

- One logical change per commit.
- PR description: what changed and **why**. The code shows what; the
  description shows why.
- Recipe PRs: cite the NixOS option path / NVCT line number / Mesa
  source reference you matched against.
- Detection PRs: include the host fixture you tested on (NixOS
  version, distro version, GPU model when relevant).

## What we will not merge

These are the hard "no" cases — the reasoning lives in `CLAUDE.md`
and `DESIGN.md`, but for quick reference:

- **Symlinking host distro Mesa into the farm.** Triggers libc ABI
  failures (`__nptl_change_stack_perm: GLIBC_PRIVATE`). The whole
  reason this project exists is to avoid that mistake.
- **`LD_LIBRARY_PATH` wrapping** in the binary, in service files, in
  tests, anywhere. Pulls host libc into Nix processes.
- **Env-var manipulation in general** (`LIBGL_DRIVERS_PATH`,
  `VK_ICD_FILENAMES`, `__GLX_VENDOR_LIBRARY_NAME`). Apps use their
  baked-in RUNPATH; we populate `/run/opengl-driver`, full stop.
- **Multi-vendor mixed configurations** (hybrid AMD/NVIDIA, eGPU
  hotswap) — out of scope for v1.
- **Non-systemd init support** — declared as future work in the
  README; one init system at a time.
- **NVIDIA driver builds from source** — use nixpkgs `mkDriver` or
  the future `HostBindMount` path; do not vendor `.run` installers.
- **Patching nixpkgs's Mesa version pin** — we use whatever nixpkgs
  ships. Version drift is upstream's call.
- **Cross-platform support** — Linux only.
