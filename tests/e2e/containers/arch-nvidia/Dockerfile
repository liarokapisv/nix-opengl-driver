# Static-comparison container: Arch with NVIDIA userspace installed via
# pacman (`nvidia-utils` + `opencl-nvidia`, no kernel module). Drives
# `verify-host-nvidia` against the resulting filesystem.
#
# Unlike Ubuntu's archive, Arch's main repos only carry the *current*
# driver version; pinning to a specific branch would require pointing
# at archive.archlinux.org. Today we accept whatever current is — the
# value of this cell is "do RPM/Arch lib layouts trip up our scanner"
# more than "what does driver 535 look like".
FROM archlinux:latest

# Stale archlinux:latest keys can't validate signatures; trust the
# image hash and skip pacman sig verification (same workaround as the
# Mesa Arch container).
RUN sed -i 's/^SigLevel.*/SigLevel = Never/' /etc/pacman.conf \
 && pacman -Syu --noconfirm curl ca-certificates xz sudo git \
                            nvidia-utils opencl-nvidia \
 && pacman -Scc --noconfirm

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
