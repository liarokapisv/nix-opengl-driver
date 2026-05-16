# 04 — Video acceleration

Two parallel video-accel stacks live in the farm: VAAPI (Intel
origin, now multi-vendor) and VDPAU (Sun/NVIDIA origin, mostly
legacy now). NVIDIA also has its own SDK pair NVENC/NVDEC that is
neither — apps link directly to those libs.

Both loaders (`libva`, `libvdpau`) are Tier-2 dispatchers documented
in [`01-dispatch.md`](01-dispatch.md). This page covers the
*backends* and which vendor uses which.

## Two parallel stacks: VAAPI vs VDPAU

| | VAAPI | VDPAU |
|---|---|---|
| Origin | Intel, 2007 | Sun + NVIDIA, 2008 |
| Loader | `libva.so.2` | `libvdpau.so.1` |
| Driver lookup | `${LIBVA_DRIVERS_PATH}/${name}_drv_video.so` | `${VDPAU_DRIVER_PATH}/libvdpau_${name}.so.1` |
| Driver path default | `/run/opengl-driver/lib/dri/` | `/run/opengl-driver/lib/vdpau/` |
| Vendor support today | All vendors (Intel, AMD, Nouveau, NVIDIA-via-bridge) | NVIDIA (native), AMD (Mesa), Nouveau (Mesa), Intel (only via the va-gl shim) |
| Going-forward | Active development | Legacy; most new apps prefer VAAPI |

The loader-and-ICD pattern is the same shape as GLVND/Vulkan: a
stable loader SONAME on the application side, a vendor `.so` on the
hardware side, dlopen'd at runtime.

## VAAPI drivers

Application links `libva.so.2` from the `libva` Tier-2 package. At
runtime, libva picks a driver based on `LIBVA_DRIVER_NAME` (or
auto-detects from the DRM device) and dlopens the corresponding
`*_drv_video.so` from `LIBVA_DRIVERS_PATH`.

| Vendor / generation | Driver `.so` | Package | YAML stub |
|---|---|---|---|
| Intel Broadwell+ (Gen8+) | `iHD_drv_video.so` | `intel-media-driver` | [`intel-media-driver.yaml`](components/intel-media-driver.yaml) |
| Intel Haswell and older | `i965_drv_video.so` | `intel-vaapi-driver` | [`intel-vaapi-driver.yaml`](components/intel-vaapi-driver.yaml) |
| AMD GCN+ | `radeonsi_drv_video.so` | `mesa` | [`mesa.yaml`](components/mesa.yaml) |
| Nouveau | `nouveau_drv_video.so` | `mesa` | [`mesa.yaml`](components/mesa.yaml) |
| NVIDIA proprietary | `nvidia_drv_video.so` | `nvidia-vaapi-driver` (bridges to `libnvcuvid.so.1`) | [`nvidia-vaapi-driver.yaml`](components/nvidia-vaapi-driver.yaml) |

Notes:
- **Intel split**: `intel-media-driver` is the actively-developed
  modern driver; `intel-vaapi-driver` (the older `i965` one) is in
  maintenance mode but is the only option on pre-Broadwell hardware.
  On modern Intel, ship `intel-media-driver` and skip
  `intel-vaapi-driver` unless detection finds Gen7-or-older.
- **NVIDIA via bridge**: `nvidia-vaapi-driver` is not from NVIDIA —
  it's a community project (originally by elFarto) that wraps
  `libnvcuvid.so.1` (NVDEC) behind the VAAPI ABI so VAAPI-only apps
  (Firefox, some video players) can hardware-decode on NVIDIA.
  Requires NVIDIA Tier 1 in the farm; falls back gracefully when
  the bridge can't find its backend.
- **Mesa-bundled VAAPI**: `radeonsi_drv_video.so` and
  `nouveau_drv_video.so` come from the main `mesa` derivation — no
  separate package, no separate YAML stub.

## VDPAU drivers

Application links `libvdpau.so.1`. dlopens
`libvdpau_${VDPAU_DRIVER}.so.1` from `VDPAU_DRIVER_PATH`.

| Driver | Source | Hardware |
|---|---|---|
| `libvdpau_nvidia.so.1` (`.<ver>`) | NVIDIA Tier 1 | NVIDIA proprietary. Native, well-supported. |
| `libvdpau_radeonsi.so.1` | `mesa` | AMD GCN+. |
| `libvdpau_nouveau.so.1` | `mesa` | NVIDIA via Nouveau. |
| `libvdpau_va_gl.so.1` | `libvdpau-va-gl` | Any GPU with working VAAPI + GL — translates VDPAU calls through VAAPI for decode and OpenGL for presentation. |

## `libvdpau-va-gl`

YAML stub: [`components/libvdpau-va-gl.yaml`](components/libvdpau-va-gl.yaml).

A shim that implements the VDPAU ABI on top of VAAPI for decode and
OpenGL for presentation. The Intel use case in particular: older
versions of `mpv`, `mplayer`, and similar players only know how to
ask for VDPAU, but Intel never shipped a native VDPAU driver.
`libvdpau-va-gl` lets those apps work on Intel by routing through
the Intel VAAPI driver.

When to include: always, when VAAPI is in the recipe and the user
has any chance of running a VDPAU-only player. The package is small
and harmless when unused.

## NVENC / NVDEC

The NVIDIA-only encode/decode SDK. **Not VAAPI / not VDPAU** — apps
link these libraries directly:

- `libnvcuvid.so.1` — NVDEC (decode). Used by FFmpeg's
  `h264_cuvid` / `hevc_cuvid` decoders, OBS, and the
  `nvidia-vaapi-driver` bridge.
- `libnvidia-encode.so.1` — NVENC (encode). Used by FFmpeg's
  `h264_nvenc` / `hevc_nvenc` / `av1_nvenc`, OBS, Streamlabs, etc.
- `libnvidia-fbc.so.1` — Frame buffer capture (full-screen
  recording).
- `libnvidia-opticalflow.so.1` — Optical-flow accelerator (motion
  estimation, frame interpolation).

All four are part of the Tier-1 NVIDIA set — already enumerated in
[`03-nvidia.md`](03-nvidia.md). Listed here so contributors browsing
"video acceleration" find them; no separate component stub.

## Discovery summary

| Env var | Effect |
|---|---|
| `LIBVA_DRIVERS_PATH` | Override default driver scan path. |
| `LIBVA_DRIVER_NAME` | Force a specific driver name (e.g. `iHD`, `radeonsi`, `nvidia`). |
| `VDPAU_DRIVER_PATH` | Override default driver scan path. |
| `VDPAU_DRIVER` | Force a specific driver (e.g. `nvidia`, `va_gl`). |

The recipe never sets these — apps rely on RUNPATH-baked defaults.
They are documented for contributors debugging driver-pickup issues
with `LIBVA_TRACE=/tmp/libva.log` and similar.
