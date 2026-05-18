//! Selection of which Nix packages go into the farm.
//!
//! `recipe.rs` is the decision layer: it takes a `Driver` (and, in
//! future, a fuller `HostSummary`) and produces a `FarmRecipe`
//! describing exactly what `nix_expr` should render.
//!
//! Today the package set is mostly unconditional — see DESIGN.md
//! §"Tier classification" and CONTRIBUTING.md §"Adding a package to
//! the recipe" rule 4 for the conditionality work that's still
//! pending (gating Intel/AMD/ROCm packages on detected GPU vendors).

use crate::detect::Driver;

/// Recipe for a single farm output (one architecture, one driver
/// stack). `FarmRecipe::from_driver` is the entry point; the field
/// shape is intentionally simple so a future `HostSummary -> Recipe`
/// pass can grow it without churning callers.
#[non_exhaustive]
pub struct FarmRecipe {
    /// Attribute paths into `pkgs` to include in `buildEnv.paths`.
    /// Rendered with a leading `with pkgs;` so bare names work.
    pub packages: Vec<&'static str>,
    /// NVIDIA driver configuration if NVIDIA is the active stack.
    pub nvidia: Option<NvidiaConfig>,
}

#[non_exhaustive]
pub struct NvidiaConfig {
    /// Driver version from `/proc/driver/nvidia/version`.
    pub version: String,
    /// `sha256_64bit` arg for `nvidiaPackages.mkDriver`. Empty when
    /// rendering a placeholder expression (e.g. `code` output before
    /// hash resolution).
    pub sha256_64bit: String,
}

impl FarmRecipe {
    /// Build a recipe for the given driver, with no NVIDIA hash yet.
    /// The caller is expected to fill in `nvidia.sha256_64bit` if it
    /// needs a buildable expression.
    pub fn from_driver(driver: &Driver) -> Self {
        // Baseline Tier 2/3 packages from nixpkgs. Citations live in
        // docs/stack/components/*.yaml and DESIGN.md §"NixOS
        // hardware.graphics mapping". Conditional gating on detected
        // GPU vendors is future work (see DESIGN.md §"Recipe
        // selection").
        let mut packages = vec![
            // Dispatch layer (Tier 2) — libGL/GLX/EGL/GLES, libvulkan,
            // libOpenCL. All search /run/opengl-driver for vendor ICDs.
            "libglvnd",
            "vulkan-loader",
            "ocl-icd",
            // Video API loaders (Tier 2) + their bridges.
            "libva",
            "libvdpau",
            "libvdpau-va-gl",
            // Vendor ICDs (Tier 3). Unconditional today — see DESIGN.md
            // §"Recipe selection" for the planned vendor-gating work.
            // amdvlk was removed from nixpkgs (AMD deprecated it; RADV via
            // Mesa is the replacement).
            "intel-media-driver",
            "intel-vaapi-driver",
            "intel-ocl",
            "rocmPackages.clr.icd",
        ];

        match driver {
            Driver::Mesa => {
                // Mesa ships its whole tree (DRI, Vulkan ICDs, VAAPI,
                // VDPAU, GBM, layers) from the main derivation; the
                // `.opencl` output supplies Clover.
                packages.push("mesa");
                packages.push("mesa.opencl");
                FarmRecipe {
                    packages,
                    nvidia: None,
                }
            }
            Driver::Nvidia(version) => {
                // nvidia-vaapi-driver is included unconditionally on
                // NVIDIA hosts; the NVIDIA driver itself is rendered
                // by nix_expr from `nvidia` rather than as a `packages`
                // entry (it's a function call, not an attribute path).
                packages.push("nvidia-vaapi-driver");
                FarmRecipe {
                    packages,
                    nvidia: Some(NvidiaConfig {
                        version: version.clone(),
                        sha256_64bit: String::new(),
                    }),
                }
            }
        }
    }
}
