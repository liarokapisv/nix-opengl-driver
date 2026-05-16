# 03 — NVIDIA (Tier 1)

NVIDIA's proprietary userspace is the only Tier-1 component: it is
kernel-ABI-locked, must match the running `nvidia.ko` exactly, and
is the only component for which a host-bind-mount sourcing strategy
is valid (see [`00-overview.md`](00-overview.md) §"The libc-ABI
invariant").

YAML stub: [`components/nvidia-x11.yaml`](components/nvidia-x11.yaml).

## The kernel-ABI lock

The NVIDIA driver is split into a kernel module (`nvidia.ko`,
`nvidia-drm.ko`, `nvidia-uvm.ko`, `nvidia-modeset.ko`) and a
userspace blob (the `libnvidia-*.so.<version>` set). The interface
between them is **not** stable — internal `ioctl` numbers, structure
layouts, and entry-point signatures change between driver releases.
Mismatched userspace + kernel will fail at the first GL/Vulkan/CUDA
call with cryptic errors like `Failed to initialize NVML` or
`Vulkan instance creation failed: ERROR_INCOMPATIBLE_DRIVER`.

The version is exposed at `/proc/driver/nvidia/version`:

```
NVRM version: NVIDIA UNIX x86_64 Kernel Module  535.183.01  Sun Mar  3 13:30:53 UTC 2024
GCC version:  gcc version 13.2.0 (GCC)
```

`src/detect.rs` parses this with a narrow regex; the version it
extracts is the **ground truth** for which userspace must be
installed. Any rebuild — driver upgrade, kernel upgrade that bumps
the module, distro automatic update — must invalidate the cached
farm and rebuild.

## The userspace set

The full NVIDIA driver userspace, grouped by role:

### Dispatch providers (glvnd loadable)
| Library | Role |
|---|---|
| `libGLX_nvidia.so.0` | NVIDIA GLX vendor (glvnd loads this). |
| `libEGL_nvidia.so.0` | NVIDIA EGL vendor (glvnd loads this). |
| `libGLESv1_CM_nvidia.so.1` | NVIDIA OpenGL ES 1 implementation. |
| `libGLESv2_nvidia.so.2` | NVIDIA OpenGL ES 2 implementation. |

### Core driver
| Library | Role |
|---|---|
| `libnvidia-glcore.so.<ver>` | Core GL implementation. |
| `libnvidia-eglcore.so.<ver>` | Core EGL implementation. |
| `libnvidia-glsi.so.<ver>` | GL system interface (window-system glue). |
| `libnvidia-tls.so.<ver>` | Thread-local storage shim. |
| `libnvidia-cfg.so.1` | Driver configuration (used by `nvidia-settings`). |

### Vulkan / ray-tracing
| Library | Role |
|---|---|
| `libnvidia-glvkspirv.so.<ver>` | SPIR-V translation. |
| `libnvidia-rtcore.so.<ver>` | Ray-tracing core. |
| `libnvidia-cbl.so.<ver>` | Common Building Library (shader compiler infra). |
| `libnvidia-vulkan-producer.so` | Vulkan-side helper for Wayland/EGLStream interop. |

### Compute
| Library | Role |
|---|---|
| `libcuda.so.1` → `libcuda.so.<ver>` | CUDA driver API. **Tier 1, in farm.** Distinct from `libcudart.so` (Tier 4 — see [`05-compute.md`](05-compute.md) §"CUDA driver vs runtime"). |
| `libnvidia-ml.so.1` | NVIDIA Management Library (NVML). Used by `nvidia-smi`, monitoring tools, Kubernetes device plugin. |
| `libnvidia-ptxjitcompiler.so.1` | PTX JIT compiler (CUDA kernel runtime compile). |
| `libnvidia-nvvm.so.4` | NVVM IR compiler. |
| `libnvidia-allocator.so.1` | Memory allocator helpers. |
| `libnvidia-opencl.so.1` | NVIDIA OpenCL ICD (loaded via ocl-icd). |

### Video
| Library | Role |
|---|---|
| `libnvcuvid.so.1` | NVDEC (decode) library. Used by FFmpeg, OBS, the `nvidia-vaapi-driver` bridge. |
| `libnvidia-encode.so.1` | NVENC (encode) library. |
| `libnvidia-fbc.so.1` | Frame buffer capture (screen recording). |
| `libnvidia-opticalflow.so.1` | Optical-flow accelerator (motion estimation). |

### OptiX
| Library | Role |
|---|---|
| `libnvoptix.so.1` | NVIDIA OptiX ray-tracing runtime. |

### Manifests
| File | Role |
|---|---|
| `share/glvnd/egl_vendor.d/10_nvidia.json` | Registers `libEGL_nvidia.so.0` with glvnd. |
| `share/vulkan/icd.d/nvidia_icd.json` | Registers NVIDIA's Vulkan ICD (its driver lib name is encoded inside; the loader dlopens it). |
| `share/vulkan/implicit_layer.d/nvidia_layers.json` | Implicit layers (Optimus, threaded optimization). |

## Source strategy 1: `NixpkgsMkDriver`

The default and currently-only-implemented strategy. nixpkgs ships a
function `linuxPackages.nvidiaPackages.mkDriver` that builds a given
NVIDIA driver version from upstream `.run` installer hashes. The
recipe overrides it with `libsOnly = true; kernel = null;` to skip
kernel-module compilation (we use the host's kernel module — we just
need matching userspace):

```nix
# excerpt mirroring templates/nix-opengl-driver.nvidia.nix.in:26-38
nvidia-libs = linuxPackages.nvidiaPackages.mkDriver {
  version    = "${version}";
  sha256_64bit = "${sha256_64bit}";
  sha256_32bit = "${sha256_32bit}";
  openSha256 = "${openSha256}";
  settingsSha256 = "${settingsSha256}";
  persistencedSha256 = "${persistencedSha256}";
}.override {
  libsOnly = true;
  kernel = null;
};
```

The `(version, sha256)` pairs come from `src/hash_store.rs`'s cache,
which is seeded from nixpkgs's `pkgs/os-specific/linux/nvidia-x11/`
manifests. If the detected version is not in the cache, the recipe
falls back to a controlled error and instructs the user to update
the cache (or, in the future, to use `HostBindMount`).

Pros: reproducible (closure-clean), works in air-gapped Nix
environments, integrates with Nix substitution.
Cons: requires a matching nixpkgs commit; bleeding-edge drivers
shipped by a distro before nixpkgs catches up will fail.

## Source strategy 2: `HostBindMount` (future work)

For the case where the host runs an NVIDIA driver newer than what
nixpkgs has packaged. Mirrors `nvidia-container-toolkit`'s approach:
discover NVIDIA libs at the host paths
(`/usr/lib/x86_64-linux-gnu/libnvidia-*`,
`/usr/lib64/libnvidia-*`, distro-dependent) and symlink them into
the farm.

A narrow set of **non-libc** transitive deps must come with the
NVIDIA libs (they're linked against and not provided by the
nixpkgs-built Mesa side of the farm):

- `libdrm.so.2` (already in farm from Mesa side — confirm same major)
- `libcap.so.2`
- `libuuid.so.1`
- `libelf.so.1` (for NVML)

These are listed by `nvidia-container-toolkit`'s
`internal/lookup/library.go` as the canonical set.

## The do-NOT-bind-mount list

The libc-ABI invariant ([`00-overview.md`](00-overview.md)) makes
these libraries **never** safe to bind-mount from the host, even
under the `HostBindMount` strategy. Pulling any of them in will
crash the Nix process with `GLIBC_PRIVATE` symbol errors or
silently corrupt libc state.

| Forbidden | Why |
|---|---|
| `libc.so.6` | Defines `GLIBC_PRIVATE` symbols used by every other glibc lib; one libc per process. |
| `libpthread.so.0` | Tightly coupled to libc; on glibc 2.34+ it's a shim into libc itself. |
| `libdl.so.2` | Same — coupled to libc; merged into libc on 2.34+. |
| `libm.so.6` | Same. |
| `librt.so.1` | Same. |
| `libresolv.so.2` | Coupled to libc and to NSS infrastructure. |
| `libnsl.so.1` | Coupled to libc. |

The `HostBindMount` implementation must filter against this list
before symlinking. The list is encoded in
[`components/nvidia-x11.yaml`](components/nvidia-x11.yaml)'s
`runtime_deps.external` for machine-readable checking.

## `nvidia-open` userspace

`nvidia-open` is NVIDIA's open-source *kernel module* (Turing and
newer). The userspace blob is **identical** to the proprietary
driver's: same `libnvidia-*.so.<ver>` set, same manifests, same
sourcing rules. The recipe's `NvidiaSource` selection does not need
to distinguish open-vs-proprietary on the userspace side; the
distinction matters only at kernel-module install time, which is
out of scope for this tool.

(The flag `hardware.nvidia.open = true` on NixOS picks the
open-kernel-module package and pairs it with the same `nvidia_x11`
userspace. We mirror this.)
