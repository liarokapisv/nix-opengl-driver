# Static-comparison container: Arch + an NVIDIA driver version from
# NVIDIA's official .run installer. See ubuntu-nvidia/Dockerfile for
# why .run instead of pacman's nvidia-utils.
FROM archlinux:latest

ARG NVIDIA_VERSION=575.64.05

# Stale archlinux:latest keys can't validate signatures; trust the
# image hash and skip pacman sig verification.
RUN sed -i 's/^SigLevel.*/SigLevel = Never/' /etc/pacman.conf \
 && pacman -Syu --noconfirm curl ca-certificates xz sudo git patchelf \
 && pacman -Scc --noconfirm

COPY tests/e2e/containers/_lib/install-nvidia-run.sh /usr/local/bin/install-nvidia-run.sh
RUN NVIDIA_VERSION=${NVIDIA_VERSION} TARGET_LIB_DIR=/usr/lib \
    /usr/local/bin/install-nvidia-run.sh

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

ENTRYPOINT ["/bin/sh", "-c", "exec nix run .#nix-opengl-driver -- verify-host-nvidia --source / --out /tmp/farm"]
