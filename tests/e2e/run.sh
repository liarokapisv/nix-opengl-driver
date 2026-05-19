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
mkdir -p "$RESULTS_DIR/mesa" "$RESULTS_DIR/mesa-hw" "$RESULTS_DIR/nvidia-host"

# Detect a working DRM render node. If present, we'll re-run the Mesa
# matrix with --device /dev/dri to exercise the hardware path through
# the same userspace farm. GHA runners have no /dev/dri, so this
# skips cleanly there.
HW_AVAILABLE=false
if [ -d /dev/dri ] && ls /dev/dri/renderD* >/dev/null 2>&1; then
  HW_AVAILABLE=true
fi
# Hardware tier omits egl: probe reports EGL vendor ("Mesa Project")
# not a renderer, so there's nothing hardware-specific to assert. The
# existing Tier 1 software egl cell already validates the EGL loader
# chain.
HW_APIS=(vulkan opengl opengl-triangle opencl)

# RusticL (Mesa's hardware OpenCL ICD via gallium) ships in mesa.opencl
# and is registered in the farm at /etc/OpenCL/vendors/rusticl.icd —
# but Mesa upstream gates it behind a runtime opt-in env var because
# the ICD is still flagged as beta. Setting RUSTICL_ENABLE to the
# common hardware gallium drivers (radeonsi for AMD, iris for Intel)
# activates it at runtime; llvmpipe is deliberately omitted from this
# list because RusticL-on-llvmpipe is a software path that would
# falsely satisfy the hardware-tier assertion.
RUSTICL_ENABLE_HW=radeonsi,iris,nouveau

# ----- Tier 1: Mesa probe matrix -----
echo "==> Building Mesa images"
for distro in "${MESA_DISTROS[@]}"; do
  echo "    - $distro"
  docker build -q -f "tests/e2e/containers/$distro/Dockerfile" -t "gpu-probe-$distro" .
done

echo "==> Running Mesa probes (software fallback path)"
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

# ----- Tier 1b: Mesa hardware acceleration via /dev/dri -----
# Re-run the Mesa probes (minus opencl, which our farm only ships PoCL
# for) with --device /dev/dri mounted. The runner asserts the loader-
# preferred device (devices[0].name) is NOT llvmpipe / lavapipe — that
# confirms hardware actually displaced the software fallback, rather
# than Mesa silently falling back when the DRM device doesn't work.
#
# Note: Vulkan enumerates ALL registered ICDs, so even on a working
# hardware run the JSON contains both the hardware device AND llvmpipe.
# Checking devices[0] (the loader-preferred) is the load-bearing check;
# scanning the whole output for "llvmpipe" would false-positive on
# Vulkan.
#
# Alternative gating for render-group-restricted hosts:
#   --group-add $(stat -c '%g' /dev/dri/renderD128)
declare -A HW_STATUS
if [ "$HW_AVAILABLE" = "true" ]; then
  echo "==> Running Mesa probes WITH --device /dev/dri (hardware path)"
  for distro in "${MESA_DISTROS[@]}"; do
    mkdir -p "$RESULTS_DIR/mesa-hw/$distro"
    for api in "${HW_APIS[@]}"; do
      out_file="$RESULTS_DIR/mesa-hw/$distro/$api.json"
      # For opencl specifically, also pass RUSTICL_ENABLE to opt RusticL
      # in; for the other APIs the env var is harmless (Mesa GL/Vulkan
      # ignore it).
      docker_env_args=(-e "RUSTICL_ENABLE=$RUSTICL_ENABLE_HW")
      if ! docker run --rm --device /dev/dri "${docker_env_args[@]}" "gpu-probe-$distro" "$api" > "$out_file" 2>&1; then
        HW_STATUS["$distro/$api"]=fail
        continue
      fi
      # Probe exited 0; verify the loader-preferred device is hardware.
      # Software-fallback indicators we reject:
      #   - llvmpipe / lavapipe — Mesa CPU rasterizers for GL/Vulkan
      #   - Portable Computing Language — PoCL CPU device prefix string
      #   - ^cpu- — PoCL device-name convention for CPU devices
      if nix shell nixpkgs#jq -c jq -e \
          '.devices[0].name | test("llvmpipe|lavapipe|Portable Computing Language|^cpu-") | not' \
          "$out_file" >/dev/null 2>&1; then
        HW_STATUS["$distro/$api"]=ok
      else
        HW_STATUS["$distro/$api"]=software-fallback
      fi
    done
  done
else
  echo "==> /dev/dri absent — skipping Mesa hardware tier"
  for distro in "${MESA_DISTROS[@]}"; do
    for api in "${HW_APIS[@]}"; do
      HW_STATUS["$distro/$api"]=skip
    done
  done
fi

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
echo "Mesa probe matrix (software fallback)"
echo "-------------------------------------"
printf "%-16s" "distro"
for api in "${APIS[@]}"; do printf " %-16s" "$api"; done
echo
for distro in "${MESA_DISTROS[@]}"; do
  printf "%-16s" "$distro"
  for api in "${APIS[@]}"; do printf " %-16s" "${MESA_STATUS["$distro/$api"]}"; done
  echo
done

echo
echo "Mesa hardware acceleration (via /dev/dri)"
echo "-----------------------------------------"
printf "%-16s" "distro"
for api in "${HW_APIS[@]}"; do printf " %-18s" "$api"; done
echo
for distro in "${MESA_DISTROS[@]}"; do
  printf "%-16s" "$distro"
  for api in "${HW_APIS[@]}"; do printf " %-18s" "${HW_STATUS["$distro/$api"]}"; done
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
# Hardware tier: skip is fine (CI / hosts without /dev/dri), but
# software-fallback / fail count as failures (the hardware path is
# expected to activate when the user mounted a real DRM device).
for k in "${!HW_STATUS[@]}"; do
  case "${HW_STATUS[$k]}" in
    fail|software-fallback) fail=1 ;;
  esac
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
