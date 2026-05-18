FROM ubuntu:24.04

# Minimal deps for the single-user Nix installer + flake usage.
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y \
    curl ca-certificates xz-utils sudo git \
 && rm -rf /var/lib/apt/lists/*

# DeterminateSystems installer handles containers without nixbld group / systemd.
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

# Pre-build the Mesa farm and the probe binary at image-build time. Capture the
# farm's store path so the runtime entrypoint can re-create the /run/opengl-driver
# symlink on container start (/run is tmpfs, so the symlink doesn't persist).
#
# CRITICAL: the tool's templates do `import <nixpkgs>`, which resolves via
# NIX_PATH — without pinning, the farm uses the container's channel-style
# nixpkgs while gpu-probe uses the flake's pinned nixpkgs. Different glibc
# versions = the libc-ABI failure DESIGN.md describes. Pin NIX_PATH to the
# flake's locked nixpkgs so both sides agree.
ENV NIX_PATH=""
RUN NIXPKGS_PATH=$(nix eval --raw --impure --expr '(builtins.getFlake "/work").inputs.nixpkgs.outPath') \
 && echo "nixpkgs=$NIXPKGS_PATH" > /nix-path \
 && FARM=$(NIX_PATH="nixpkgs=$NIXPKGS_PATH" nix run .#nix-opengl-driver -- build 2>&1 | tail -1) \
 && echo "$FARM" > /opengl-driver-path \
 && nix build .#gpu-probe --no-link --print-out-paths

# Entrypoint wrapper: restore the symlink each run, then exec gpu-probe.
RUN printf '#!/bin/sh\nln -sfn "$(cat /opengl-driver-path)" /run/opengl-driver\nexec nix run .#gpu-probe -- "$@"\n' > /entrypoint.sh \
 && chmod +x /entrypoint.sh

ENTRYPOINT ["/entrypoint.sh"]
