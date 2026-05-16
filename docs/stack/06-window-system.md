# 06 — Window-system integration & Vulkan layers

Components that sit between the GPU driver and the windowing system
(Wayland compositors, X11) plus the Vulkan layer ecosystem
(validation, overlays, capture, WSI shims).

None of these are *required* for basic GL/Vulkan/compute to work —
they enable specific use cases (Wayland on NVIDIA, frame-rate
overlays, validation during development). Include opportunistically.

## Wayland integration

NVIDIA's GBM support arrived years after Mesa's; bridging packages
exist to fill the gap for Wayland compositors that want to use
NVIDIA's EGL.

### egl-wayland
YAML stub: [`components/egl-wayland.yaml`](components/egl-wayland.yaml).

Provides `libnvidia-egl-wayland.so.1`, the EGL-on-Wayland platform
plugin. Registered via an EGL external-platform manifest at
`share/egl/egl_external_platform.d/`. Required for NVIDIA-on-Wayland
on compositors that use EGLStreams (the older path) and for the
unified GBM/EGL path on modern NVIDIA + Wayland setups.

Include in the recipe when NVIDIA is the active vendor and Wayland
is in use. Harmless on X11.

### egl-gbm
YAML stub: [`components/egl-gbm.yaml`](components/egl-gbm.yaml).

Provides `libnvidia-egl-gbm.so.1`, the EGL-on-GBM platform plugin
for NVIDIA. Lets compositors that prefer GBM (`wlroots`-based:
Sway, Hyprland, river; also recent Mutter and KWin) work with NVIDIA
without falling back to EGLStreams. Pairs with `egl-wayland`.

Include with `egl-wayland`. Both are small.

**Packaging caveat (2026-05-16):** `egl-gbm` is a separate nixpkgs
attribute only on the `master` channel; it has not landed in
`nixos-24.11` or `nixos-25.05`. On stable branches the recipe must
either pin a newer nixpkgs, vendor the derivation, or skip this
component. The stub at
[`components/egl-gbm.yaml`](components/egl-gbm.yaml) records the
caveat in its `notes` field.

## X11 control surface

### libXNVCtrl
The NVIDIA settings panel API. Owns `libXNVCtrl.so.0`. Used by
`nvidia-settings` and by some monitoring tools (`nvtop`). Lives in
the proprietary driver package (Tier 1) — not in the farm by default
because most apps don't need it; the `nvidia-settings` package
brings its own reference at install time.

Documented here for completeness — there is **no separate YAML stub**;
the library is part of the Tier-1 NVIDIA package
([`nvidia-x11.yaml`](components/nvidia-x11.yaml)) and the recipe
does not currently separate it out.

## Vulkan layers

Vulkan layers are intercept libraries that sit between the
application and the loader, registered via JSON manifests at
`share/vulkan/{explicit,implicit}_layer.d/`. Each manifest names a
layer `.so` and metadata; the loader dlopens it when activated.

### Implicit vs explicit

- **Implicit** (`share/vulkan/implicit_layer.d/`): auto-loaded for
  every Vulkan instance unless the user opts out
  (`VK_LOADER_LAYERS_DISABLE`, `DISABLE_LAYER_*` env vars). Most
  overlay and capture layers use this — installing the package is
  what activates them.
- **Explicit** (`share/vulkan/explicit_layer.d/`): must be opted in
  per-instance via `VK_INSTANCE_LAYERS` or the app's
  `VkInstanceCreateInfo.ppEnabledLayerNames`. The validation layer
  uses this — you don't want validation in production.

### Validation
YAML stub: [`components/vulkan-validation-layers.yaml`](components/vulkan-validation-layers.yaml).

Provides `VkLayer_khronos_validation` (explicit layer). The Khronos
reference validation layer. Used by every Vulkan developer; not
useful in production. Include in the recipe when the user opts in
("developer mode") — never by default on a desktop install.

### Overlay (MangoHud)
YAML stub: [`components/mangohud.yaml`](components/mangohud.yaml).

Provides `VkLayer_MANGOHUD_overlay` (implicit) and the
`libMangoHud.so` GL-side shim. FPS / frametime / hardware-counter
overlay. Popular with the gaming crowd. Include opportunistically
on desktops; never by default in headless / CI farms.

Configuration via `~/.config/MangoHud/MangoHud.conf` or
`MANGOHUD_CONFIG` env var; the recipe doesn't manage that.

### WSI shim (gamescope)
YAML stub: [`components/gamescope-wsi.yaml`](components/gamescope-wsi.yaml).

Provides `VkLayer_FROG_gamescope_wsi`, the Vulkan WSI shim Valve's
`gamescope` uses to intercept window-system calls so it can act as
a microcompositor. Only useful when gamescope itself is running;
the layer is a no-op otherwise. Include if `gamescope` is in the
user's profile.

### Mesa-shipped layers (cross-link)
`VkLayer_MESA_overlay` and `VkLayer_MESA_device_select` ship with
the main `mesa` package and are automatically present whenever Mesa
is in the farm. See [`02-mesa.md`](02-mesa.md) §"Vulkan layers".

### NVIDIA-shipped layers (cross-link)
`VK_LAYER_NV_optimus` (the Optimus-prefer-NVIDIA layer) ships with
the Tier-1 NVIDIA package's
`share/vulkan/implicit_layer.d/nvidia_layers.json`. See
[`03-nvidia.md`](03-nvidia.md) §"Manifests".

## Layer JSON discovery

The loader builds its layer list by scanning:
1. `share/vulkan/explicit_layer.d/` and `implicit_layer.d/` under
   every directory in `XDG_DATA_DIRS` and a hard-coded set
   (`/etc/vulkan/`, `/usr/local/share/vulkan/`,
   `/usr/share/vulkan/`).
2. The nixpkgs `vulkan-loader` is patched to also scan
   `/run/opengl-driver/share/vulkan/` — that's how farm-installed
   layers are picked up.
3. Per-user: `~/.config/vulkan/` and `~/.local/share/vulkan/`.

Env-var overrides (recipe never sets these):
- `VK_LAYER_PATH` — replace search dirs with a colon-separated list.
- `VK_ADD_LAYER_PATH` — prepend extra dirs.
- `VK_INSTANCE_LAYERS` — explicit layers to enable.
- `VK_LOADER_LAYERS_ENABLE` / `DISABLE` — fine-grained per-layer.

When debugging "why isn't my layer loading?", `VK_LOADER_DEBUG=all`
in the environment makes the loader log every discovery step.
