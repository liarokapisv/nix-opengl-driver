FROM fedora:latest

RUN dnf install -y curl ca-certificates xz sudo git \
 && dnf clean all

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

# Pin NIX_PATH to the flake's locked nixpkgs so the farm's glibc matches the
# probe's glibc — see ubuntu Dockerfile for the libc-ABI rationale.
ENV NIX_PATH=""
RUN NIXPKGS_PATH=$(nix eval --raw --impure --expr '(builtins.getFlake "/work").inputs.nixpkgs.outPath') \
 && FARM=$(NIX_PATH="nixpkgs=$NIXPKGS_PATH" nix run .#nix-opengl-driver -- build 2>&1 | tail -1) \
 && echo "$FARM" > /opengl-driver-path \
 && nix build .#gpu-probe --no-link --print-out-paths

RUN printf '#!/bin/sh\nln -sfn "$(cat /opengl-driver-path)" /run/opengl-driver\nexec nix run .#gpu-probe -- "$@"\n' > /entrypoint.sh \
 && chmod +x /entrypoint.sh

ENTRYPOINT ["/entrypoint.sh"]
