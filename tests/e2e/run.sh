#!/usr/bin/env bash
# Local e2e matrix runner. Builds each distro image (Ubuntu / Arch / Fedora),
# runs each probe (vulkan / egl / opengl / opencl), writes per-cell JSON to
# tests/e2e/results/<distro>/<api>.json, and prints a summary table.
# Exits non-zero if any cell failed.

set -euo pipefail

REPO_ROOT=$(git rev-parse --show-toplevel)
cd "$REPO_ROOT"

DISTROS=(ubuntu-24.04 arch fedora)
APIS=(vulkan egl opengl opencl)

RESULTS_DIR=tests/e2e/results
rm -rf "$RESULTS_DIR"
mkdir -p "$RESULTS_DIR"

echo "==> Building images"
for distro in "${DISTROS[@]}"; do
  echo "    - $distro"
  docker build -q -f "tests/e2e/containers/$distro/Dockerfile" -t "gpu-probe-$distro" .
done

echo "==> Running probes"
declare -A STATUS
for distro in "${DISTROS[@]}"; do
  mkdir -p "$RESULTS_DIR/$distro"
  for api in "${APIS[@]}"; do
    out_file="$RESULTS_DIR/$distro/$api.json"
    if docker run --rm "gpu-probe-$distro" "$api" > "$out_file" 2>&1; then
      STATUS["$distro/$api"]=ok
    else
      STATUS["$distro/$api"]=fail
    fi
  done
done

echo
echo "Results"
echo "-------"
printf "%-16s" "distro"
for api in "${APIS[@]}"; do printf " %-8s" "$api"; done
echo
for distro in "${DISTROS[@]}"; do
  printf "%-16s" "$distro"
  for api in "${APIS[@]}"; do printf " %-8s" "${STATUS["$distro/$api"]}"; done
  echo
done

# Exit non-zero on any failure
for k in "${!STATUS[@]}"; do
  if [[ "${STATUS[$k]}" == "fail" ]]; then
    echo
    echo "FAIL: at least one matrix cell failed. See tests/e2e/results/ for details."
    exit 1
  fi
done

echo
echo "PASS: all $((${#DISTROS[@]} * ${#APIS[@]})) cells succeeded."
