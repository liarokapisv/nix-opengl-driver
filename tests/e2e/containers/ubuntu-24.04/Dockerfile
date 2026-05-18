FROM ubuntu:24.04

# Minimal deps for the single-user Nix installer + flake usage.
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y \
    curl ca-certificates xz-utils sudo git \
 && rm -rf /var/lib/apt/lists/*

# DeterminateSystems installer handles containers without nixbld group / systemd.
RUN curl --proto '=https' --tlsv1.2 -sSf -L https://install.determinate.systems/nix \
    | sh -s -- install linux --init none --no-confirm \
        --extra-conf "experimental-features = nix-command flakes"

ENV PATH=/nix/var/nix/profiles/default/bin:$PATH

# Bake the source into the image. Auto-detects to Mesa because
# /proc/driver/nvidia/version is absent inside the container.
WORKDIR /work
COPY . /work

# Pre-build the Mesa farm and the probe binary at image-build time so each
# runtime invocation just executes the probe. The build subcommand materializes
# /run/opengl-driver inside the container.
RUN nix run .#nix-opengl-driver -- build \
 && nix build .#gpu-probe --no-link --print-out-paths

ENTRYPOINT ["nix", "run", ".#gpu-probe", "--"]
