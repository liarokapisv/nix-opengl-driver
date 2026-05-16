# Component YAML schema

Every file in this directory (except this one) is a YAML stub
describing one component that can enter `/run/opengl-driver`. The
stubs are human-readable documentation and a machine-readable
recipe-input data file in one. Filename stem = the `name` field.

## Authoritative shape

Omit optional keys rather than setting them to `null`. Required keys
are marked `[req]`; everything else is optional.

```yaml
name: libglvnd                          # [req] short identifier, matches filename stem
display_name: libglvnd                  # [req] human-readable label
tier: 2                                 # [req] 1 | 2 | 3 | 4

sourcing:                               # [req]
  strategy: nixpkgs                     # [req] nixpkgs | nixpkgs-or-host-bindmount | host-bindmount-only | out-of-scope
  nixpkgs_attr: libglvnd                # attr path under pkgs.* — required unless strategy=out-of-scope
  nixpkgs_attr_32: pkgsi686Linux.libglvnd  # optional; omit if no 32-bit variant ships
  kernel_locked: false                  # [req] true => userspace must match running kernel module

purpose: |                              # [req] one paragraph, prose. Two-space indented multiline.
  GL dispatch layer. Provides libGL/libGLX/libEGL/libOpenGL/libGLESv2
  SONAMEs and selects the actual vendor implementation at runtime via
  EGL vendor JSON + __GLX_VENDOR_LIBRARY_NAME.

sonames:                                # libraries this component installs into /run/opengl-driver/lib
  - libGL.so.1
  - libGLX.so.0
  # ...

manifests:                              # files this component installs into /run/opengl-driver/share or /etc
  egl_vendor_dirs:                      # share/glvnd/egl_vendor.d/*.json producers
    - share/glvnd/egl_vendor.d/
  vulkan_icd_dirs:                      # share/vulkan/icd.d/*.json producers
    - share/vulkan/icd.d/
  vulkan_layer_dirs:                    # share/vulkan/{explicit,implicit}_layer.d/*.json producers
    - share/vulkan/implicit_layer.d/
  opencl_vendors:                       # /etc/OpenCL/vendors/*.icd producers
    - /etc/OpenCL/vendors/

discovery:                              # how the runtime finds this component or its plugins
  search_paths:                         # paths the loader scans at runtime
    - /run/opengl-driver/share/glvnd/egl_vendor.d/
  env_overrides:                        # env vars that override discovery (we never set these)
    - __EGL_VENDOR_LIBRARY_FILENAMES
    - __GLX_VENDOR_LIBRARY_NAME

runtime_deps:                           # what this component needs at runtime
  internal:                             # other components in this YAML set
    - name: vulkan-loader
      required: false
    - name: libdrm
      required: true
  external:                             # OS-level deps
    - libc                              # ABI-coupled; NEVER bind-mount from host

nixos_option: implicit-via-mesa         # [req] hardware.graphics.package | hardware.graphics.extraPackages | hardware.nvidia.package | implicit-via-mesa | n/a

authoritative_sources:                  # for "go check upstream"
  - https://github.com/NVIDIA/libglvnd
  - nixpkgs:pkgs/development/libraries/libglvnd/default.nix

notes: |                                # free-form context
  Pre-2017, libGL.so.1 was provided directly by Mesa or NVIDIA, with
  alternatives-style switching. glvnd ended that war.
```

## Field semantics

### `tier`
Matches the four-tier model in [`../00-overview.md`](../00-overview.md)
and the authoritative table in
[`../../../DESIGN.md`](../../../DESIGN.md) §"Tier classification of
GPU userspace":
- **1** — kernel-ABI-locked (NVIDIA-only at the moment).
- **2** — loader/dispatcher.
- **3** — vendor implementation / extra package.
- **4** — application closure; not in farm. Stubs with `tier: 4`
  exist only as cross-reference anchors and must set
  `sourcing.strategy: out-of-scope`.

### `sourcing.strategy`
- `nixpkgs` — always built from nixpkgs. The default for everything
  except NVIDIA userspace.
- `nixpkgs-or-host-bindmount` — both strategies are valid; the tool
  picks one based on `--nvidia-source` (or whatever the CLI surfaces).
  Currently used only by `nvidia-x11`.
- `host-bindmount-only` — never built; only bind-mounted. Reserved
  for a hypothetical "host has NVIDIA but no matching nixpkgs version"
  case; not currently used.
- `out-of-scope` — documented for context but not in the farm. Used
  by Tier-4 stubs.

### `sourcing.kernel_locked`
`true` means: the component's ABI is tied to a kernel module's
internal interfaces. The recipe must re-build whenever the kernel
module version changes. Currently true only for `nvidia-x11`.

### `nixos_option`
Which `hardware.*` option, on a stock NixOS install, pulls this
component into the farm. Values:
- `hardware.graphics.package` — the main Mesa derivation. Default
  contents.
- `hardware.graphics.extraPackages` — the user-supplied list. Vendor
  add-ons.
- `hardware.nvidia.package` — pulled via the `nvidia.nix` module's
  injection of `nvidia_x11.out` into `extraPackages`.
- `implicit-via-mesa` — propagated as a build/runtime dep of
  `pkgs.mesa`, never explicitly listed.
- `n/a` — Tier-4 or other not-applicable.

Full mapping with citations: [`../08-nixos-options.md`](../08-nixos-options.md).

### `manifests.*` / `discovery.search_paths`
Two sides of the same coin:
- `manifests.*` — paths this component **writes** into the farm.
- `discovery.search_paths` — paths this component (as a loader)
  **reads** at runtime.
Most components have one or the other; a few (e.g. `libglvnd`) have
both because they read their own vendor-registration files.

### `runtime_deps.external`
OS-level libraries. When this list contains `libc`, `libpthread`,
`libdl`, `libm`, `librt`, `libresolv`, or `libnsl`, **never**
bind-mount this component from the host — the libc-ABI invariant
([`../00-overview.md`](../00-overview.md)) makes that a runtime
crash. The presence of `libc` in this field is the schema-level
encoding of that rule.

### `authoritative_sources`
Two URL/path conventions:
- `https://…` — upstream project URL.
- `nixpkgs:path/in/repo` — a path relative to the nixpkgs root,
  branch implicitly `nixos-24.11`.

## Validation

Author-time:
```bash
nix shell nixpkgs#yq-go -c sh -c '
  for f in docs/stack/components/*.yaml; do
    yq eval "." "$f" >/dev/null || { echo "BAD: $f"; exit 1; }
  done
'
```

Schema conformance is currently enforced by review, not by a JSON
Schema. If/when a JSON Schema is written, it should live at
`docs/stack/components/_schema.json` and the verification command in
the plan should be updated.
