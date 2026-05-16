# Claude guidance for nix-opengl-driver

`nix-opengl-driver` is a host-aware Nix-expression builder that produces
and maintains the `/run/opengl-driver` symlink farm on non-NixOS Linux
hosts. nixpkgs binaries have `/run/opengl-driver/lib` baked into their
RUNPATH at build time; without this directory, they fail to find drivers.

## Read first

Before doing any non-trivial work in this repo, read:

- [`DESIGN.md`](./DESIGN.md) — architectural rationale, the libc-ABI
  invariant, tier classification, NixOS `hardware.graphics` mapping,
  authoritative upstream sources (NVCT, nix-gl-host, etc.), architecture
  invariants, farm output layout, codebase layout target, and
  out-of-scope items.
- [`CONTRIBUTING.md`](./CONTRIBUTING.md) — toolchain, recipe
  contribution workflow, citation vocabulary, code-quality rules,
  commit/PR hygiene, and the hard-no list of changes that will not be
  merged.
- [`docs/stack/INDEX.md`](./docs/stack/INDEX.md) — ecosystem map:
  layer-by-layer component inventory (dispatchers, Mesa, NVIDIA,
  video, compute, window-system, 32-bit, NixOS options, deprecated),
  with per-component YAML stubs in `docs/stack/components/`.

All three files apply as if their content were inlined here.

## Critical rules (auto-loaded subset)

Full rationale lives in [`DESIGN.md`](./DESIGN.md) and the full hard-no
list lives in
[`CONTRIBUTING.md`](./CONTRIBUTING.md#what-we-will-not-merge). The
libc-ABI failure mode is severe and silent (runtime
`__nptl_change_stack_perm: GLIBC_PRIVATE` errors), so the most
failure-prone rules are repeated here for AI auto-load context:

- **Never set `LD_LIBRARY_PATH` to host multiarch paths**
  (`/usr/lib/x86_64-linux-gnu`, etc.) — pulls host libc into the Nix
  process.
- **Never symlink host distro Mesa into the farm.** Mesa always comes
  from nixpkgs.
- **NVIDIA host bind-mount is the only allowed host-sourced exception**,
  and only for kernel-locked libs plus a narrow set of non-libc
  transitive deps (`libdrm`, `libcap`, `libuuid`). Never `libc` /
  `libpthread` / `libdl` / `libm` / `librt`.
- **No env-var wrapping anywhere** — not in the CLI, not in service
  files, not in tests. Apps use their baked-in RUNPATH.
- **Toolchain: `nix develop` only.** Never `nix-shell -p`, never
  `nix profile install`, never `nix-env`.
