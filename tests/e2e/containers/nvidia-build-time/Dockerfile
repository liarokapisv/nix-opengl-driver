# Build-time-vs-reference NVIDIA comparison container.
#
# Goal: validate that nixpkgs's `nvidiaPackages.mkDriver { version=V; }`
# produces a library set equivalent to NVIDIA's official `.run`
# installer at the same version V, modulo the libs nixpkgs's
# `builder.sh` deliberately deletes (the DENYLIST set).
#
# This is a separate test from the host-nvidia matrix:
#   - `*-nvidia/Dockerfile` cells test that `host_nvidia::assemble`
#     correctly mirrors what's on disk (the .run extraction).
#   - This cell tests that NIXPKGS's build-time farm correctly mirrors
#     what NVIDIA officially shipped.
#
# No distro dimension here — `mkDriver` is distro-independent. Single
# Ubuntu base for simplicity.
FROM ubuntu:24.04

ARG NVIDIA_VERSION=575.64.05

RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y \
    curl ca-certificates xz-utils sudo git patchelf \
 && rm -rf /var/lib/apt/lists/*

# Nix with cache.nixos.org-only substituter (see other Dockerfiles for
# rationale; avoids install.determinate.systems stalls).
RUN curl --proto '=https' --tlsv1.2 -sSf -L https://install.determinate.systems/nix \
    | sh -s -- install linux --init none --no-confirm \
        --extra-conf "experimental-features = nix-command flakes" \
        --extra-conf "substituters = https://cache.nixos.org/" \
        --extra-conf "trusted-public-keys = cache.nixos.org-1:6NCHdD59X431o0gWypbMrAURkbJ16ZPMQFGspcDShjY=" \
        --extra-conf "extra-substituters = " \
        --extra-conf "extra-trusted-public-keys = "

ENV PATH=/nix/var/nix/profiles/default/bin:$PATH
ENV NIX_PATH=""

WORKDIR /work
COPY . /work

# Build the tool. Pin NIX_PATH to the flake's nixpkgs so the build-time
# NVIDIA farm uses the same libc the tool itself was built against.
RUN NIXPKGS_PATH=$(nix eval --raw --impure --expr '(builtins.getFlake "/work").inputs.nixpkgs.outPath') \
 && echo "nixpkgs=$NIXPKGS_PATH" > /etc/nix-path.flake \
 && nix build .#nix-opengl-driver --no-link --print-out-paths

# Download + extract the canonical .run reference once at image-build
# time, so each `docker run` skips the network fetch.
RUN curl --fail --location --show-error \
      --retry 5 --retry-delay 10 --retry-connrefused \
      -o /tmp/installer.run \
      "https://us.download.nvidia.com/XFree86/Linux-x86_64/${NVIDIA_VERSION}/NVIDIA-Linux-x86_64-${NVIDIA_VERSION}.run" \
 && chmod +x /tmp/installer.run \
 && /tmp/installer.run --extract-only --target /tmp/run-ref >/dev/null \
 && rm /tmp/installer.run

# Entrypoint: build the nixpkgs farm at this version (downloads the
# NVIDIA driver internally via nixpkgs's fetcher, ~150-300MB), then
# diff its lib SONAME set against /tmp/run-ref.
#
# The build-time NVIDIA farm is unfree + requires NVIDIA license
# acceptance; our nvidia.nix.in template already sets both
# config.allowUnfree = true and config.nvidia.acceptLicense = true.
ENV NVIDIA_VERSION_RUNTIME=${NVIDIA_VERSION}
ENTRYPOINT ["/bin/sh", "-c", "set -e; NIX_PATH=$(cat /etc/nix-path.flake) exec nix run .#nix-opengl-driver -- verify-build-time-nvidia --version $NVIDIA_VERSION_RUNTIME --reference /tmp/run-ref"]
