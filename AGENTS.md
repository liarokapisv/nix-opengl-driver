<!-- bmad:context -->
<!-- Verified 2026-12-28 against 992106b. Managed by bmad-project-context; edits inside this block are replaced on refresh. Keep anything you want preserved outside the markers. -->

## nix-opengl-driver

Host-aware Nix-expression builder that produces and maintains the `/run/opengl-driver` symlink farm on non-NixOS Linux hosts. nixpkgs binaries have `/run/opengl-driver/lib` baked into their RUNPATH at build time; without this directory they fail to find drivers. Rust cargo workspace: `crates/nix-opengl-driver` (the CLI) and `crates/gpu-probe` (test probe). Rationale and rules live in `DESIGN.md`, `CONTRIBUTING.md` and `docs/stack/INDEX.md`; planning output lives in `_bmad-output/`.

## Policy

The libc-ABI failure mode is severe and silent (runtime `__nptl_change_stack_perm: GLIBC_PRIVATE` errors).

- **Never set `LD_LIBRARY_PATH` to host multiarch paths** (`/usr/lib/x86_64-linux-gnu`, etc.) — pulls host libc into the Nix process.
- **Never symlink host distro Mesa into the farm.** Mesa always comes from nixpkgs.
- NVIDIA host bind-mount is the only allowed host-sourced exception, and only for kernel-locked libs plus a narrow set of non-libc transitive deps (`libdrm`, `libcap`, `libuuid`). Never `libc` / `libpthread` / `libdl` / `libm` / `librt`.
- No env-var wrapping anywhere — not in the CLI, not in service files, not in tests. Apps use their baked-in RUNPATH.
- Toolchain: `nix develop` only. Never `nix-shell -p`, never `nix profile install`, never `nix-env`.
- Before any non-trivial work, read `DESIGN.md` (libc-ABI invariant, tiers, architecture invariants, out-of-scope list) and `CONTRIBUTING.md` (recipe workflow, citation vocabulary, hard-no list). Both apply as if inlined here.
- Adding a farm component? Read `docs/stack/INDEX.md` and add or update its stub in `docs/stack/components/`.

## Where things are

- The farm expression that is actually built is rendered from `crates/nix-opengl-driver/templates/*.nix.in` by `src/build.rs`. `src/recipe.rs` and `src/nix_expr.rs` are not declared in `main.rs` and are not compiled; change the templates, not those files.
- Host NVIDIA farm assembly and both `verify-*` subcommands: `crates/nix-opengl-driver/src/host_nvidia.rs`.
- End-to-end matrix: `tests/e2e/run.sh` and `tests/e2e/containers/` (needs Docker).

## Running and verifying

- Run cargo through the dev shell: `nix develop -c cargo ...`.
- CI gate (`.github/workflows/ci-cargo.yml`): `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`.

## Known pitfalls

- `DESIGN.md` "Codebase layout" and the `README.md` usage block lag the code (templates still exist; newer flags and subcommands are missing). Trust the code and `--help`.
- The deny lints and `#![forbid(unsafe_code)]` that `CONTRIBUTING.md` requires are not configured in any `Cargo.toml` or source file; follow them by hand, clippy will not catch violations.

<!-- /bmad:context -->
