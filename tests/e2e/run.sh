#!/usr/bin/env bash
# Local e2e runner. Two tiers:
#
#   1. Mesa probe matrix: builds Ubuntu / Arch / Fedora images that install
#      Nix, materialize the Mesa farm via our tool, and run gpu-probe for
#      each of Vulkan / EGL / OpenGL / OpenCL. Writes per-cell JSON to
#      tests/e2e/results/mesa/<distro>/<api>.json.
#
#   2. Host-NVIDIA static comparison: builds an Ubuntu image that installs
#      NVIDIA's headless userspace (libnvidia-*) via apt and runs
#      `nix-opengl-driver verify-host-nvidia --source /` against its own
#      filesystem. The test passes if every NVIDIA library Ubuntu shipped
#      is covered by host_nvidia::LIB_PATTERNS AND reached the assembled
#      farm — i.e. no `uncovered_nvidia_libs` and no `missing_in_farm`.
#      No GPU is required; this is a static path/file comparison.
#
# Exit non-zero if any cell failed.

set -euo pipefail

REPO_ROOT=$(git rev-parse --show-toplevel)
cd "$REPO_ROOT"

MESA_DISTROS=(ubuntu-24.04 arch fedora)
APIS=(vulkan egl opengl opencl)
NVIDIA_VERSION=${NVIDIA_VERSION:-550}

RESULTS_DIR=tests/e2e/results
rm -rf "$RESULTS_DIR"
mkdir -p "$RESULTS_DIR/mesa" "$RESULTS_DIR/nvidia-host"

# ----- Tier 1: Mesa probe matrix -----
echo "==> Building Mesa images"
for distro in "${MESA_DISTROS[@]}"; do
  echo "    - $distro"
  docker build -q -f "tests/e2e/containers/$distro/Dockerfile" -t "gpu-probe-$distro" .
done

echo "==> Running Mesa probes"
declare -A MESA_STATUS
for distro in "${MESA_DISTROS[@]}"; do
  mkdir -p "$RESULTS_DIR/mesa/$distro"
  for api in "${APIS[@]}"; do
    out_file="$RESULTS_DIR/mesa/$distro/$api.json"
    if docker run --rm "gpu-probe-$distro" "$api" > "$out_file" 2>&1; then
      MESA_STATUS["$distro/$api"]=ok
    else
      MESA_STATUS["$distro/$api"]=fail
    fi
  done
done

# ----- Tier 2: Host-NVIDIA static comparison -----
echo "==> Building Ubuntu-NVIDIA static-comparison image (NVIDIA_VERSION=$NVIDIA_VERSION)"
NVIDIA_STATUS=skip
if docker build -q --build-arg "NVIDIA_VERSION=$NVIDIA_VERSION" \
   -f tests/e2e/containers/ubuntu-nvidia/Dockerfile \
   -t gpu-probe-ubuntu-nvidia . ; then
  echo "==> Running verify-host-nvidia"
  if docker run --rm gpu-probe-ubuntu-nvidia > "$RESULTS_DIR/nvidia-host/verify.log" 2>&1; then
    NVIDIA_STATUS=ok
  else
    NVIDIA_STATUS=fail
  fi
else
  echo "    (build failed — check network / apt restricted-repo access)"
  NVIDIA_STATUS=build-failed
fi

# ----- Summary -----
echo
echo "Mesa probe matrix"
echo "-----------------"
printf "%-16s" "distro"
for api in "${APIS[@]}"; do printf " %-8s" "$api"; done
echo
for distro in "${MESA_DISTROS[@]}"; do
  printf "%-16s" "$distro"
  for api in "${APIS[@]}"; do printf " %-8s" "${MESA_STATUS["$distro/$api"]}"; done
  echo
done

echo
echo "Host-NVIDIA static comparison (driver $NVIDIA_VERSION)"
echo "-----------------------------"
printf "ubuntu-nvidia    %s\n" "$NVIDIA_STATUS"

# ----- Exit -----
fail=0
for k in "${!MESA_STATUS[@]}"; do
  [[ "${MESA_STATUS[$k]}" == "fail" ]] && fail=1
done
[[ "$NVIDIA_STATUS" == "fail" || "$NVIDIA_STATUS" == "build-failed" ]] && fail=1

if (( fail )); then
  echo
  echo "FAIL: at least one cell failed. See tests/e2e/results/ for details."
  exit 1
fi

echo
echo "PASS: all cells succeeded."
