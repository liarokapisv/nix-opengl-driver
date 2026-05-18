# TODO

Ongoing work that is **deferred** from the current focus (Mesa containers + locally-runnable Mesa test suite). Items here should be picked up after the Mesa slice is green.

## Tool enhancements

- **Driver-mode flags — LANDED.** `--mesa`, `--nvidia-build-time <VERSION>`, `--nvidia-host-detector`, `--host-nvidia` are in a mutually-exclusive group. Old `--force-mesa` / `--force-nvidia` kept as hidden aliases. Tests in `crates/nix-opengl-driver/src/cli.rs::tests`.
- **`--output-dir <PATH>` — LANDED.** Overrides the default `/run/opengl-driver` target in the tmpfiles rule. Threads through `tmpfiles::print_rule` / `tmpfiles::install_rule`.
- **`--expr-file <PATH>` — LANDED.** Bypasses the template generator and `nix-build`s the supplied expression. Used by `code`, `build`, `sync`. See `build::build_from_expr_file`.
- **`--host-nvidia` implementation — LANDED.** `host_nvidia::assemble` scans `HOST_LIB_DIRS` (`/usr/lib/x86_64-linux-gnu`, `/usr/lib64`, multiarch variants) for NVIDIA library prefixes (`libcuda.so`, `libnvidia-*`, `libGLX_nvidia.so`, etc.) plus the narrow non-libc transitive deps (`libdrm`, `libcap`, `libuuid`) allowed by CLAUDE.md. Copies are placed under `<farm>/lib/`, SONAME aliases are derived from `patchelf --print-soname`, and each copy gets `patchelf --set-rpath '$ORIGIN'` so NVIDIA→NVIDIA transitive deps resolve within the farm. ICD/EGL/OpenCL manifests are symlinked into `share/{vulkan,glvnd,egl}` and `etc/OpenCL/vendors`. `nvidia-smi` (and friends) are symlinked into `bin/`. `--output-dir` controls where the farm is materialized; default is `/run/opengl-driver`. The tool's nix derivation wraps `patchelf` onto PATH at build time. Tests in `crates/nix-opengl-driver/src/host_nvidia.rs::tests`.
  - **Still verify** under a real Ubuntu+NVIDIA container that the patchelf-rewritten RUNPATH is sufficient and that no host libc/libpthread sneaks in via a missed pattern. Plug-into the matrix from the next bullet.
- **Template placeholders for CUDA discovery — DEFERRED.** Support `{CUDA_URL}`, `{CUDA_HASH}`, `{CUDA_VERSION}` substitution in generated Nix expressions; the builder fills them in after version detection and `nix-prefetch`. Needs a CUDA-version detector first (e.g. `nvidia-smi --query-gpu=cuda_version --format=csv`).

## NVIDIA test coverage

- **`verify-host-nvidia` subcommand — LANDED.** Point it at a `.deb`-extraction root (from `dpkg-deb -x libnvidia-*.deb <dir>`) via `--source`, optionally `--out` for the assembled comparison farm. The command runs `host_nvidia::assemble_with(HostScan::rebased_under(<dir>))`, then computes two diffs against the source tree:
  1. `missing_in_farm`: libraries the source had that matched our patterns but didn't reach the farm (internal copy/alias bug — should always be empty).
  2. `uncovered_nvidia_libs`: libraries whose basename looks NVIDIA-related (`libnvidia-*`, `libcuda*`, `libGLX_nvidia*`, etc.) but don't match `LIB_PATTERNS` — i.e. new libraries an Ubuntu .deb shipped that need to be added to the pattern set.
  
  Exits non-zero on a non-empty diff in either bucket. Tests in `host_nvidia::tests::{uncovered_libs_flagged, assemble_with_rebased_root_finds_everything}`.



- **Ubuntu container test for `--host-nvidia` — LANDED.** `tests/e2e/containers/ubuntu-nvidia/Dockerfile` installs the headless NVIDIA userspace via `apt` (`libnvidia-gl-$V`, `libnvidia-compute-$V`, `libnvidia-extra-$V`, `libnvidia-common-$V`, `libnvidia-decode-$V`, `libnvidia-encode-$V`, `libnvidia-cfg1-$V`, `libnvidia-fbc1-$V`; no DKMS, no kernel module), then runs `verify-host-nvidia --source /`. Build arg `NVIDIA_VERSION` selects the driver branch. The container exits with the verify subcommand's exit code: 0 only if every Ubuntu-shipped NVIDIA lib is in `LIB_PATTERNS` AND reached the assembled farm. `tests/e2e/run.sh` runs this as Tier 2 alongside the Mesa Tier 1.

- **Build-time NVIDIA farm test with pinned versions — DEFERRED.** Separate from the host-nvidia comparison above. Verify the symlinkfarm produced by `--nvidia-build-time <V>` (nixpkgs `nvidiaPackages.mkDriver`) resolves and link-checks for an explicit version. Compare the nixpkgs-built farm tree against the apt-installed Ubuntu tree for the same version `V` to catch divergence between nixpkgs's mkDriver and NVIDIA's official userspace. Probably another container variant alongside `ubuntu-nvidia`.

- **Run `gpu-probe` inside NVIDIA containers — DEFERRED.** Without real silicon, `vkCreateInstance` fails at the kernel boundary; NVIDIA coverage stays symlinkfarm-output comparison only until we have an AWS spot harness (Tier B).

## Tier B (later, deferred per design discussion)

- Terraform for persistent S3 + IAM + instance profile.
- `ci-orchestrator` Rust crate that spawns EC2 spot fleet, polls termination, fetches results from S3.
- `.github/workflows/ci-gpu.yml` invoking the orchestrator.
- `.github/workflows/reaper.yml` hourly cleanup of `Ephemeral=true` instances older than 2h.
- AMD vendor matrix on `g4ad.xlarge` (RADV/AMDVLK/AMD-PRO).
- Optional `--trace` flag on probes that wraps each in `strace -f -e openat -y` and captures opened paths into the result JSON.
