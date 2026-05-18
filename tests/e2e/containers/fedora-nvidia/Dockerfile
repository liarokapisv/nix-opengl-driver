# Static-comparison container: Fedora with NVIDIA userspace installed
# from RPMFusion (the third-party repo that hosts the NVIDIA driver
# packages; Fedora's own repos don't carry it for licensing reasons).
# Drives `verify-host-nvidia` against the resulting filesystem.
#
# Like the Arch container, this uses whatever the current driver is —
# we're testing that RPMFusion's lib layout doesn't trip up our scanner,
# not pinning a specific version. The packages we install carry only
# the userspace; the akmod / kernel module ones are explicitly excluded
# to avoid DKMS triggers.
FROM fedora:latest

# Enable RPMFusion (free + nonfree) for NVIDIA packages.
RUN dnf install -y \
    "https://download1.rpmfusion.org/free/fedora/rpmfusion-free-release-$(rpm -E %fedora).noarch.rpm" \
    "https://download1.rpmfusion.org/nonfree/fedora/rpmfusion-nonfree-release-$(rpm -E %fedora).noarch.rpm" \
 && dnf install -y --setopt=install_weak_deps=False \
    curl ca-certificates xz sudo git \
    xorg-x11-drv-nvidia-libs \
    xorg-x11-drv-nvidia-cuda-libs \
    xorg-x11-drv-nvidia-cuda \
 && dnf clean all

RUN curl --proto '=https' --tlsv1.2 -sSf -L https://install.determinate.systems/nix \
    | sh -s -- install linux --init none --no-confirm \
        --extra-conf "experimental-features = nix-command flakes" \
        --extra-conf "substituters = https://cache.nixos.org/" \
        --extra-conf "trusted-public-keys = cache.nixos.org-1:6NCHdD59X431o0gWypbMrAURkbJ16ZPMQFGspcDShjY="

ENV PATH=/nix/var/nix/profiles/default/bin:$PATH

WORKDIR /work
COPY . /work

ENV NIX_PATH=""
RUN NIXPKGS_PATH=$(nix eval --raw --impure --expr '(builtins.getFlake "/work").inputs.nixpkgs.outPath') \
 && nix build .#nix-opengl-driver --no-link --print-out-paths

ENTRYPOINT ["/bin/sh", "-c", "exec nix run .#nix-opengl-driver -- verify-host-nvidia --source / --out /tmp/farm"]
