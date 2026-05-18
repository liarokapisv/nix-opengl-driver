FROM fedora:latest

RUN dnf install -y curl ca-certificates xz sudo git \
 && dnf clean all

# DeterminateSystems installer handles containers without nixbld group / systemd.
RUN curl --proto '=https' --tlsv1.2 -sSf -L https://install.determinate.systems/nix \
    | sh -s -- install linux --init none --no-confirm \
        --extra-conf "experimental-features = nix-command flakes"

ENV PATH=/nix/var/nix/profiles/default/bin:$PATH

WORKDIR /work
COPY . /work

RUN nix run .#nix-opengl-driver -- build \
 && nix build .#gpu-probe --no-link --print-out-paths

ENTRYPOINT ["nix", "run", ".#gpu-probe", "--"]
