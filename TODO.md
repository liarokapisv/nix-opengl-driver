# TODO

Ongoing work that is **deferred** from the current focus (Mesa containers + locally-runnable Mesa test suite). Items here should be picked up after the Mesa slice is green.

## Tool enhancements

- **Add explicit driver-mode flags to the CLI.** Today the `build` subcommand auto-detects via `detect.rs` (Mesa if no `/proc/driver/nvidia/version`, otherwise NVIDIA). Add:
  - `--mesa` — force Mesa farm regardless of host detection.
  - `--nvidia-build-time` — render the NVIDIA farm using a pinned nixpkgs `nvidiaPackages.mkDriver` version (no host-detection step).
  - `--nvidia-host-detector` — default NVIDIA path: detect host version via `/proc/driver/nvidia/version`, resolve hash, build.
  - `--host-nvidia` — **runtime mode**: do not build a nixpkgs-derived farm. Instead, take the list of artifacts that nvidia-container-toolkit/CDI is bind-mounting into the container and assemble the symlinkfarm from those, possibly running `patchelf --set-rpath` over them (nix-gl-host does this; verify whether it's still needed against current nixpkgs RUNPATHs).
  - `--output-dir <path>` — override the default `/run/opengl-driver` target. Required for in-container testing where multiple farm variants need to coexist.
- **Template placeholders for CUDA discovery.** Support `{CUDA_URL}`, `{CUDA_HASH}`, `{CUDA_VERSION}` substitution in generated Nix expressions; the builder fills them in after version detection and `nix-prefetch`.
- **Allow user-provided expression override.** A `--expr-file <path>` flag that bypasses the generator entirely and feeds the file straight to `nix build`. The auto-generated expression remains available via the existing `code` subcommand.

## NVIDIA test coverage (deferred until tool flags above land)

- **Build-time NVIDIA farm test with pinned versions.** Verify the symlinkfarm produced by `--nvidia-build-time` resolves and links against an explicit nixpkgs NVIDIA driver version (e.g. 550.x, 535.x). For both Mesa and NVIDIA recipes, assert the farm output passes a static link-check before any runtime test.
- **Ubuntu container test with build-time NVIDIA farm.** A dedicated container that installs the **same** NVIDIA driver version via `apt` (so the host-equivalent userspace is on disk at known paths), then has our tool produce the build-time NVIDIA farm pinned to that same version. Compare the two trees.
- **`--host-nvidia` mode test.** Container has the NVIDIA driver installed via the distro package manager (no DKMS — use the headless `libnvidia-gl-X libnvidia-compute-X nvidia-utils-X` variants). Invoke `nix-opengl-driver build --host-nvidia` to assemble the farm from bind-mount-style host paths. Compare against the build-time NVIDIA farm output from the corresponding pinned version. **Do not run `gpu-probe` against NVIDIA containers** — without real silicon, `vkCreateInstance` will fail at the kernel boundary. NVIDIA coverage is symlinkfarm-output comparison only, not loader-end-to-end.
- **Full integrated local test suite.** Extend `tests/e2e/run.sh` to cover the Mesa probes **and** the NVIDIA symlinkfarm-inspection matrices in one invocation.

## Tier B (later, deferred per design discussion)

- Terraform for persistent S3 + IAM + instance profile.
- `ci-orchestrator` Rust crate that spawns EC2 spot fleet, polls termination, fetches results from S3.
- `.github/workflows/ci-gpu.yml` invoking the orchestrator.
- `.github/workflows/reaper.yml` hourly cleanup of `Ephemeral=true` instances older than 2h.
- AMD vendor matrix on `g4ad.xlarge` (RADV/AMDVLK/AMD-PRO).
- Optional `--trace` flag on probes that wraps each in `strace -f -e openat -y` and captures opened paths into the result JSON.
