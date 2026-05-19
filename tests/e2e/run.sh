#!/usr/bin/env bash
# Local e2e runner. Two tiers:
#
#   1. Mesa probe matrix: builds Ubuntu / Arch / Fedora images that install
#      Nix, materialize the Mesa farm via our tool, and run gpu-probe for
#      each of Vulkan / EGL / OpenGL / OpenCL. Writes per-cell JSON to
#      tests/e2e/results/mesa/<distro>/<api>.json.
#
#   2. Pinned-version host-NVIDIA static comparison: for each
#      (distro, NVIDIA driver version) cell, builds an image that lays
#      out the exact NVIDIA .run-installer bytes at the distro's
#      canonical lib paths, then runs `nix-opengl-driver
#      verify-host-nvidia --source /` against its own filesystem. The
#      test passes if every NVIDIA library NVIDIA ships at that version
#      is covered by host_nvidia::LIB_PATTERNS AND reached the
#      assembled farm. No GPU required.
#
#      The .run installer (not distro packaging) is used so the SAME
#      exact NVIDIA version can be tested on all three distros — distro
#      archives can't deliver that (RPMFusion pins one branch per
#      Fedora release; Ubuntu/Arch cadences differ).
#
# Exit non-zero if any cell failed.

set -euo pipefail

REPO_ROOT=$(git rev-parse --show-toplevel)
cd "$REPO_ROOT"

MESA_DISTROS=(ubuntu-24.04 arch fedora)
# Probes split into:
#   enumeration probes (loader+ICD chain only): vulkan / egl / opengl / opencl
#   workload probes (actual GPU op + verified output): opengl-triangle
APIS=(vulkan egl opengl opencl opengl-triangle)

NVIDIA_DISTROS=(ubuntu-nvidia arch-nvidia fedora-nvidia)
# Three driver branches spanning ~2024-2025, all T4-supported,
# all reachable on NVIDIA's CDN.
NVIDIA_VERSIONS=(535.230.02 550.163.01 575.64.05)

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

# ----- Tier 2: Pinned-version NVIDIA static comparison -----
echo "==> Building NVIDIA static-comparison images (3 distros × 3 versions)"
declare -A NVIDIA_STATUS
for distro in "${NVIDIA_DISTROS[@]}"; do
  for v in "${NVIDIA_VERSIONS[@]}"; do
    tag="gpu-probe-${distro}-${v}"
    echo "    - $distro @ $v"
    if docker build -q \
        --build-arg "NVIDIA_VERSION=$v" \
        -f "tests/e2e/containers/$distro/Dockerfile" \
        -t "$tag" . ; then
      NVIDIA_STATUS["$distro/$v"]=pending
    else
      NVIDIA_STATUS["$distro/$v"]=build-failed
    fi
  done
done

echo "==> Running verify-host-nvidia in each pinned image"
for distro in "${NVIDIA_DISTROS[@]}"; do
  for v in "${NVIDIA_VERSIONS[@]}"; do
    [ "${NVIDIA_STATUS["$distro/$v"]}" = "build-failed" ] && continue
    tag="gpu-probe-${distro}-${v}"
    log="$RESULTS_DIR/nvidia-host/${distro}-${v}.log"
    if docker run --rm "$tag" > "$log" 2>&1; then
      NVIDIA_STATUS["$distro/$v"]=ok
    else
      NVIDIA_STATUS["$distro/$v"]=fail
    fi
  done
done

# ----- Tier 3: build-time-vs-.run comparison -----
# Validates that nixpkgs's `nvidiaPackages.mkDriver { version=V; }`
# produces a library set equivalent to NVIDIA's official .run installer
# at the same V, modulo libs nixpkgs's builder.sh deliberately deletes.
# No distro dimension here — mkDriver is distro-independent. Iterates
# the same three pinned versions as Tier 2.
echo "==> Building build-time-vs-.run comparison images"
declare -A BT_STATUS
for v in "${NVIDIA_VERSIONS[@]}"; do
  echo "    - nvidia-build-time @ $v"
  if docker build -q \
      --build-arg "NVIDIA_VERSION=$v" \
      -f tests/e2e/containers/nvidia-build-time/Dockerfile \
      -t "gpu-probe-nvidia-build-time-${v}" . ; then
    BT_STATUS["$v"]=pending
  else
    BT_STATUS["$v"]=build-failed
  fi
done

echo "==> Running verify-build-time-nvidia in each pinned image"
for v in "${NVIDIA_VERSIONS[@]}"; do
  [ "${BT_STATUS["$v"]}" = "build-failed" ] && continue
  log="$RESULTS_DIR/nvidia-host/build-time-${v}.log"
  if docker run --rm "gpu-probe-nvidia-build-time-${v}" > "$log" 2>&1; then
    BT_STATUS["$v"]=ok
  else
    BT_STATUS["$v"]=fail
  fi
done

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
echo "NVIDIA static comparison (pinned, .run installer)"
echo "-------------------------------------------------"
printf "%-16s" "distro"
for v in "${NVIDIA_VERSIONS[@]}"; do printf " %-13s" "$v"; done
echo
for distro in "${NVIDIA_DISTROS[@]}"; do
  printf "%-16s" "$distro"
  for v in "${NVIDIA_VERSIONS[@]}"; do
    printf " %-13s" "${NVIDIA_STATUS["$distro/$v"]}"
  done
  echo
done

echo
echo "NVIDIA build-time-vs-.run comparison (nixpkgs mkDriver vs upstream)"
echo "-------------------------------------------------------------------"
printf "%-16s" "version"
for v in "${NVIDIA_VERSIONS[@]}"; do printf " %-13s" "$v"; done
echo
printf "%-16s" "nixpkgs-vs-run"
for v in "${NVIDIA_VERSIONS[@]}"; do
  printf " %-13s" "${BT_STATUS["$v"]}"
done
echo

# ----- Exit -----
fail=0
for k in "${!MESA_STATUS[@]}"; do
  [[ "${MESA_STATUS[$k]}" == "fail" ]] && fail=1
done
for k in "${!NVIDIA_STATUS[@]}"; do
  case "${NVIDIA_STATUS[$k]}" in
    fail|build-failed) fail=1 ;;
  esac
done
for k in "${!BT_STATUS[@]}"; do
  case "${BT_STATUS[$k]}" in
    fail|build-failed) fail=1 ;;
  esac
done

if (( fail )); then
  echo
  echo "FAIL: at least one cell failed. See tests/e2e/results/ for details."
  exit 1
fi

echo
echo "PASS: all cells succeeded."
