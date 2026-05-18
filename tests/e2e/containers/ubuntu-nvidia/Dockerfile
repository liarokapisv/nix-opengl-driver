# Static-comparison container: Ubuntu 24.04 with NVIDIA userspace installed
# via apt (no DKMS, no kernel module), driving `verify-host-nvidia` against
# the resulting filesystem. The container's success criterion is the
# subcommand's exit code: every NVIDIA library Ubuntu's .debs install must
# either match `LIB_PATTERNS` (and reach the assembled farm) or be flagged
# as an uncovered coverage gap.
#
# This is the test the TODO entry "Ubuntu container test with build-time
# NVIDIA farm" calls for, scoped to the host-nvidia path. No GPU is needed.
FROM ubuntu:24.04

# Pin the driver branch. Override at build time:
#   docker build --build-arg NVIDIA_VERSION=550 ...
# 550 is a current stable; 535 is the LTS-style branch. Both ship the same
# library set, only versioned filenames differ.
ARG NVIDIA_VERSION=550

# Base deps for the Nix installer.
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y \
    curl ca-certificates xz-utils sudo git \
 && rm -rf /var/lib/apt/lists/*

# Install NVIDIA userspace — the exact set of packages that
# nvidia-container-toolkit bind-mounts from a host with the proprietary
# driver installed. NO kernel modules, NO DKMS triggers.
#
#   libnvidia-gl-*      libGLX_nvidia, libEGL_nvidia, libGLES*_nvidia,
#                       libnvidia-glcore, libnvidia-eglcore, libnvidia-glsi,
#                       libnvidia-glvkspirv, libnvidia-tls, libnvidia-rtcore,
#                       libnvidia-allocator, libnvidia-vulkan-producer,
#                       libnvidia-egl-wayland, libnvidia-egl-gbm
#   libnvidia-compute-* libcuda, libcudadebugger, libnvidia-ml,
#                       libnvidia-ptxjitcompiler, libnvidia-nvvm,
#                       libnvidia-fatbinaryloader, libnvidia-opencl,
#                       libnvidia-gpucomp, libnvidia-compiler, libnvidia-ngx
#   libnvidia-extra-*   libnvidia-pkcs11*, libnvoptix, libnvidia-cbl
#   libnvidia-common-*  ICD manifests (vulkan icd.d/*, glvnd/egl_vendor.d/*,
#                       OpenCL/vendors/nvidia.icd, EGL external-platform JSON)
#   libnvidia-decode-*  libnvcuvid, libnvidia-decode, libnvidia-opticalflow
#   libnvidia-encode-*  libnvidia-encode
#   libnvidia-cfg1-*    libnvidia-cfg
#   libnvidia-fbc1-*    libnvidia-fbc (frame buffer capture)
#   nvidia-utils-*      nvidia-smi, nvidia-debugdump (best-effort; may pull
#                       in xorg if recommends slip through — keep
#                       --no-install-recommends strict)
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y \
    --no-install-recommends \
    libnvidia-gl-${NVIDIA_VERSION} \
    libnvidia-compute-${NVIDIA_VERSION} \
    libnvidia-extra-${NVIDIA_VERSION} \
    libnvidia-common-${NVIDIA_VERSION} \
    libnvidia-decode-${NVIDIA_VERSION} \
    libnvidia-encode-${NVIDIA_VERSION} \
    libnvidia-cfg1-${NVIDIA_VERSION} \
    libnvidia-fbc1-${NVIDIA_VERSION} \
    nvidia-utils-${NVIDIA_VERSION} \
 && rm -rf /var/lib/apt/lists/*

# Nix.
RUN curl --proto '=https' --tlsv1.2 -sSf -L https://install.determinate.systems/nix \
    | sh -s -- install linux --init none --no-confirm \
        --extra-conf "experimental-features = nix-command flakes" \
        --extra-conf "substituters = https://cache.nixos.org/" \
        --extra-conf "trusted-public-keys = cache.nixos.org-1:6NCHdD59X431o0gWypbMrAURkbJ16ZPMQFGspcDShjY="

ENV PATH=/nix/var/nix/profiles/default/bin:$PATH

WORKDIR /work
COPY . /work

# Pin NIX_PATH to the flake's locked nixpkgs (same libc as the tool) and
# pre-build the tool so each `docker run` just executes it.
ENV NIX_PATH=""
RUN NIXPKGS_PATH=$(nix eval --raw --impure --expr '(builtins.getFlake "/work").inputs.nixpkgs.outPath') \
 && echo "NIX_PATH=nixpkgs=$NIXPKGS_PATH" > /etc/environment.nix-opengl-driver \
 && nix build .#nix-opengl-driver --no-link --print-out-paths

# Entrypoint: run verify-host-nvidia against the container's own
# filesystem (apt installed NVIDIA libs at standard paths). Exit code
# from the verify subcommand becomes the container exit code:
#   0 → every NVIDIA lib Ubuntu shipped is covered by LIB_PATTERNS
#       and reached the assembled farm
#   1 → uncovered libs or copy-path bugs — full report on stderr
ENTRYPOINT ["/bin/sh", "-c", "exec nix run .#nix-opengl-driver -- verify-host-nvidia --source / --out /tmp/farm"]
