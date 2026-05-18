#!/usr/bin/env bash
# Lay out an exact NVIDIA driver version on the container's filesystem
# at distro-canonical paths, sourced from NVIDIA's official .run
# installer rather than from distro packaging.
#
# Why .run-installer over distro packaging:
#   - Identical byte-for-byte across Ubuntu / Arch / Fedora — the
#     `verify-host-nvidia` matrix can pin to the same exact version on
#     all three distros, which distro packaging can't deliver (RPMFusion
#     pins one branch per Fedora release; Ubuntu/Arch cadences differ).
#   - URL is stable: NVIDIA keeps every driver they've ever released
#     on their CDN (us.download.nvidia.com).
#   - Unmodified upstream — we test against NVIDIA's actual binaries,
#     not distro-patched variants.
#
# Required env vars:
#   NVIDIA_VERSION  e.g. 575.64.05
#   TARGET_LIB_DIR  e.g. /usr/lib/x86_64-linux-gnu (Debian/Ubuntu)
#                        /usr/lib (Arch)
#                        /usr/lib64 (Fedora/RHEL)
#
# Prerequisites in the host image: curl, patchelf, and either bash or
# /bin/sh. The .run installer's --extract-only step needs no nvidia
# kernel module, no root permissions beyond writing to TARGET_LIB_DIR.

set -euo pipefail

: "${NVIDIA_VERSION:?must be set, e.g. 575.64.05}"
: "${TARGET_LIB_DIR:?must be set, e.g. /usr/lib/x86_64-linux-gnu}"

INSTALLER_URL="https://us.download.nvidia.com/XFree86/Linux-x86_64/${NVIDIA_VERSION}/NVIDIA-Linux-x86_64-${NVIDIA_VERSION}.run"
WORKDIR="$(mktemp -d)"
trap 'rm -rf "$WORKDIR"' EXIT

echo "==> Downloading NVIDIA ${NVIDIA_VERSION} from ${INSTALLER_URL}"
# NVIDIA's CDN occasionally drops connections under load; retry a few
# times with backoff before bailing.
curl --fail --location --show-error \
     --retry 5 --retry-delay 10 --retry-connrefused \
     -o "$WORKDIR/installer.run" \
     "$INSTALLER_URL"
chmod +x "$WORKDIR/installer.run"

echo "==> Extracting installer"
"$WORKDIR/installer.run" --extract-only --target "$WORKDIR/extract" >/dev/null

EX="$WORKDIR/extract"

# ----- libraries ----------------------------------------------------
# Copy every versioned .so file (libcuda.so.<VER>, libnvidia-ml.so.<VER>, …)
# into TARGET_LIB_DIR. We also pick up versioned files like
# libnvidia-egl-wayland.so.1.1.13 whose version suffix isn't the
# driver version. These all live in the top level of $EX.
#
# Record the list of files we just placed so the SONAME-alias step
# below operates ONLY on NVIDIA libs — not on any pre-existing system
# libs that share the directory. On Arch /usr/lib already holds
# libncursesw.so / libncursesw.so.6 / libncursesw.so.6.6 (the system
# ncurses shipped by the base image); iterating *all* `*.so.*` here
# would have patchelf re-resolve their SONAMEs and we'd create cycles
# like libncursesw.so.6 → libncursesw.so → libncursesw.so.6 (ELOOP),
# which bricks /bin/sh on Arch.
echo "==> Laying libraries out under $TARGET_LIB_DIR"
mkdir -p "$TARGET_LIB_DIR"
mapfile -t COPIED < <(
  find "$EX" -maxdepth 1 -type f -name '*.so.*' -printf '%f\n'
)
find "$EX" -maxdepth 1 -type f -name '*.so.*' -exec cp -t "$TARGET_LIB_DIR" '{}' +

# Distro installs ship SONAME-named symlinks (libcuda.so.1 → libcuda.so.<VER>).
# The .run extraction doesn't — the installer creates them at install
# time. We re-create them here using each ELF's actual DT_SONAME, which
# matches what nvidia-container-toolkit and Debian/RPM packaging would
# produce.
echo "==> Creating SONAME alias symlinks"
for base in "${COPIED[@]}"; do
  f="$TARGET_LIB_DIR/$base"
  [ -f "$f" ] || continue
  soname="$(patchelf --print-soname "$f" 2>/dev/null || true)"
  [ -z "$soname" ] && continue
  [ "$soname" = "$base" ] && continue
  ln -sfn "$base" "$TARGET_LIB_DIR/$soname"
done

# ----- manifests ----------------------------------------------------
echo "==> Surfacing ICD / EGL / OpenCL manifests at canonical paths"
mkdir -p \
  /usr/share/vulkan/icd.d \
  /usr/share/vulkan/implicit_layer.d \
  /usr/share/glvnd/egl_vendor.d \
  /usr/share/egl/egl_external_platform.d \
  /etc/OpenCL/vendors

# Vulkan ICD + implicit layers
[ -f "$EX/nvidia_icd.json" ] && cp "$EX/nvidia_icd.json" /usr/share/vulkan/icd.d/
[ -f "$EX/nvidia_layers.json" ] && cp "$EX/nvidia_layers.json" /usr/share/vulkan/implicit_layer.d/

# libglvnd EGL vendor manifest
[ -f "$EX/10_nvidia.json" ] && cp "$EX/10_nvidia.json" /usr/share/glvnd/egl_vendor.d/

# EGL external-platform manifests (Wayland, GBM, XCB, Xlib)
for m in 10_nvidia_wayland.json 15_nvidia_gbm.json 20_nvidia_xcb.json 20_nvidia_xlib.json; do
  [ -f "$EX/$m" ] && cp "$EX/$m" /usr/share/egl/egl_external_platform.d/
done

# OpenCL ICD
[ -f "$EX/nvidia.icd" ] && cp "$EX/nvidia.icd" /etc/OpenCL/vendors/

echo "==> Done — driver $NVIDIA_VERSION laid out at $TARGET_LIB_DIR"
ls -1 "$TARGET_LIB_DIR"/lib{cuda,nvidia-ml,GLX_nvidia}.so.* 2>/dev/null | head -5 || true
