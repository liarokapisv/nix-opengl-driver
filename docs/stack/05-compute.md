# 05 — Compute

GPU compute APIs in the farm: OpenCL (Khronos, multi-vendor), Level
Zero (Khronos, Intel-led), and the kernel-locked half of CUDA. The
*runtime* halves of CUDA/HIP/etc. are explicitly Tier 4 — they live
in the application's own closure, not in the farm. This page is the
canonical statement of that split.

## OpenCL

Single loader (`libOpenCL.so.1` from `ocl-icd`,
[`01-dispatch.md`](01-dispatch.md) §"ocl-icd"). Vendors register an
ICD `.so` via `/etc/OpenCL/vendors/${name}.icd` files; each file is
one line containing the absolute path to the vendor library.

| Vendor / target | ICD library | Package | YAML stub |
|---|---|---|---|
| Intel modern (NEO) | `libigdrcl.so` | `intel-compute-runtime` | [`intel-compute-runtime.yaml`](components/intel-compute-runtime.yaml) |
| Intel CPU (legacy) | `libintelocl.so` | `intel-ocl` | [`intel-ocl.yaml`](components/intel-ocl.yaml) |
| AMD modern (ROCm) | `libamdocl64.so` | `rocmPackages.clr.icd` | [`rocm-clr-icd.yaml`](components/rocm-clr-icd.yaml) |
| AMD / Mesa generic | `libRusticlOpenCL.so` (RustiCL) or `libMesaOpenCL.so` (Clover, deprecated) | `mesa.opencl` | [`mesa.yaml`](components/mesa.yaml) (opt-in `mesa.opencl` output) |
| NVIDIA | `libnvidia-opencl.so.1` | Tier-1 NVIDIA userspace | [`nvidia-x11.yaml`](components/nvidia-x11.yaml) |
| Portable CPU | `libpocl.so` | `pocl` | (not currently in recipe; add as opt-in) |

Notes:
- **Intel NEO** is the production OpenCL driver. `intel-compute-runtime`
  ships both NEO (`libigdrcl.so`) and the Level Zero driver
  (`libze_intel_gpu.so.1`) — see Level Zero section below.
- **`intel-ocl`** is the older CPU-side ICD; rarely useful on modern
  systems. Skip unless detection explicitly finds a use case.
- **Mesa Clover vs RustiCL**: Clover is being phased out; RustiCL
  (Rust rewrite) is the going-forward path. Both ship from
  `mesa.opencl`. Useful for Mesa-supported GPUs that lack a vendor
  ICD (older AMD, Nouveau).
- **NVIDIA OpenCL** comes from the Tier-1 NVIDIA package — it is
  kernel-locked, not a separate nixpkgs derivation. The recipe gets
  it "for free" whenever NVIDIA is detected.

## CUDA — the Tier 1 / Tier 4 split

CUDA has two halves with very different sourcing rules. This is the
single most common confusion when contributors look at the recipe.

| Library | Tier | Source | What it is |
|---|---|---|---|
| `libcuda.so.1` | **Tier 1** | NVIDIA driver (kernel-locked) | The CUDA **driver** API. Talks to the kernel module. In the farm. |
| `libcudart.so.<ver>` | **Tier 4** | Application closure | The CUDA **runtime** API. Statically linked or bundled with PyTorch / TensorFlow / CUDA Toolkit. **NOT in the farm.** |
| cuDNN, NCCL, TensorRT | **Tier 4** | Application closure | Higher-level libs. Bundled with the app or with nixpkgs's `cudaPackages` set. **NOT in the farm.** |
| `libnvcuvid.so.1` | **Tier 1** | NVIDIA driver | NVDEC — decode. In the farm (see [`04-video.md`](04-video.md)). |
| `libnvoptix.so.1` | **Tier 1** | NVIDIA driver | OptiX ray-tracing runtime. In the farm. |

**Load-bearing rule**: if you're tempted to add `libcudart.so` to
the recipe, re-read the tier model. The CUDA runtime is built and
versioned independently of the driver; it lives with the
application. Putting it in the farm pins the system to one CUDA
runtime version and breaks every other app.

This mirrors how `nvidia-container-toolkit` mounts the driver libs
into containers but expects the container image to ship its own
CUDA runtime. Same architecture, different transport.

## Level Zero

Intel oneAPI's lower-level compute API. Sits parallel to OpenCL:
single loader + vendor ICDs.

| Library | Role | Package |
|---|---|---|
| `libze_loader.so.1` | Khronos Level Zero loader | `level-zero` ([`level-zero.yaml`](components/level-zero.yaml)) |
| `libze_intel_gpu.so.1` | Intel GPU driver | `intel-compute-runtime` ([`intel-compute-runtime.yaml`](components/intel-compute-runtime.yaml)) |

Discovery uses a registry directory similar to Vulkan:
`share/level-zero/drivers.d/*.json`. Less well-documented than the
Vulkan or OpenCL equivalents — the upstream `level-zero` README is
the authoritative source.

Include in the recipe when the user runs Intel oneAPI workloads
(SYCL, DPC++) or when `intel-compute-runtime` is already present
(at which point both `libigdrcl.so` and `libze_intel_gpu.so.1`
become available — they share a build).

## ROCm runtime

AMD's compute stack on top of `amdgpu`. Two components matter for
farm scope:

| Package | Role | In farm? |
|---|---|---|
| `rocmPackages.clr.icd` | OpenCL ICD (`libamdocl64.so`) | **Yes** — included on AMD hosts where the user wants OpenCL. |
| `rocmPackages.rocm-runtime` | HIP runtime, language runtime, BLAS/FFT libraries | **No** — Tier 4, ships with the application. |
| `rocmPackages.rocminfo` / `rocm-smi` | Diagnostic tools | Not in farm; install separately. |

When to include `rocmPackages.clr.icd`: when detection finds an
AMD GPU and the user wants OpenCL. Note `clr.icd` is the modern
replacement for the older `rocm-opencl-icd` attr — see
[`09-deprecated.md`](09-deprecated.md) §"`rocm-opencl-icd` →
`rocmPackages.clr.icd`".

HIP applications (anything built with `hipcc`, AMD's `pyTorch`
builds, GROMACS HIP) ship their own runtime in the app closure —
exactly the same Tier-4 pattern as CUDA runtime. The farm does not
need to provide anything HIP-specific beyond the OpenCL ICD.
