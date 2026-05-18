# Static-comparison container: Ubuntu 24.04 + an NVIDIA driver version
# laid out from NVIDIA's official .run installer (NOT from apt).
#
# Why .run-installer instead of apt:
#   - Same exact NVIDIA version bytes across Ubuntu/Arch/Fedora — apt's
#     libnvidia-gl-N gives "current micro of branch N", whose exact
#     point release differs over time and across distros. RPMFusion
#     pins one branch per Fedora release; we can't get the same three
#     versions on all three distros via distro packaging at all.
#   - Stable URL: NVIDIA keeps every released driver on their CDN.
#   - Tests the upstream binary set; distro-repackaging quirks are
#     covered separately by the (deferred) current-tracking matrix.
#
# Build:
#   docker build --build-arg NVIDIA_VERSION=575.64.05 \
#     -f tests/e2e/containers/ubuntu-nvidia/Dockerfile \
#     -t gpu-probe-ubuntu-nvidia-575.64.05 .
FROM ubuntu:24.04

ARG NVIDIA_VERSION=575.64.05

# Base deps: Nix installer + the .run extract + the install script's
# patchelf calls.
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y \
    curl ca-certificates xz-utils sudo git patchelf \
 && rm -rf /var/lib/apt/lists/*

# Lay out the specified NVIDIA version at Ubuntu's multiarch lib path.
COPY tests/e2e/containers/_lib/install-nvidia-run.sh /usr/local/bin/install-nvidia-run.sh
RUN NVIDIA_VERSION=${NVIDIA_VERSION} TARGET_LIB_DIR=/usr/lib/x86_64-linux-gnu \
    /usr/local/bin/install-nvidia-run.sh

# DeterminateSystems Nix installer with cache.nixos.org pinning (see
# the Mesa containers for the rationale on this substituter choice).
RUN curl --proto '=https' --tlsv1.2 -sSf -L https://install.determinate.systems/nix \
    | sh -s -- install linux --init none --no-confirm \
        --extra-conf "experimental-features = nix-command flakes" \
        --extra-conf "substituters = https://cache.nixos.org/" \
        --extra-conf "trusted-public-keys = cache.nixos.org-1:6NCHdD59X431o0gWypbMrAURkbJ16ZPMQFGspcDShjY=" \
        --extra-conf "extra-substituters = " \
        --extra-conf "extra-trusted-public-keys = "

ENV PATH=/nix/var/nix/profiles/default/bin:$PATH

WORKDIR /work
COPY . /work

ENV NIX_PATH=""
RUN NIXPKGS_PATH=$(nix eval --raw --impure --expr '(builtins.getFlake "/work").inputs.nixpkgs.outPath') \
 && nix build .#nix-opengl-driver --no-link --print-out-paths

# Entrypoint: run verify-host-nvidia against the .run-laid-out filesystem.
ENTRYPOINT ["/bin/sh", "-c", "exec nix run .#nix-opengl-driver -- verify-host-nvidia --source / --out /tmp/farm"]
