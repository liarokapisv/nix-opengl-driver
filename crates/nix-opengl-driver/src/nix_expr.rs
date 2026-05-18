//! Programmatic rendering of the Nix expression for one farm output.
//!
//! Replaces the previous Handlebars `templates/*.nix.in` files.
//! Keeping the rendering in Rust lets us drive structural variation
//! (conditional packages, 32-bit parallel farm) from `FarmRecipe`
//! without text substitution.

use crate::recipe::FarmRecipe;
use std::fmt::Write as _;

/// Render the full Nix expression for the given recipe. The output
/// is suitable to write as `default.nix` and pass to `nix build -f`.
pub fn render(recipe: &FarmRecipe) -> String {
    let mut out = String::with_capacity(1024);

    // `let` block: pkgs import plus, for NVIDIA, the
    // `nvidiaPackages` binding the buildEnv path needs.
    out.push_str("let\n");
    out.push_str("  pkgs = import <nixpkgs> {\n");
    out.push_str("    config.allowUnfree = true;\n");
    if recipe.nvidia.is_some() {
        out.push_str("    config.nvidia.acceptLicense = true;\n");
    }
    out.push_str("  };\n");
    if recipe.nvidia.is_some() {
        out.push_str("  inherit (pkgs.linuxPackages) nvidiaPackages;\n");
    }
    out.push_str("in\n");

    out.push_str("pkgs.buildEnv {\n");
    out.push_str("  name = \"nix-opengl-driver\";\n");
    out.push_str("  paths = with pkgs; [\n");

    for pkg in &recipe.packages {
        let _ = writeln!(out, "    {pkg}");
    }

    if let Some(nv) = recipe.nvidia.as_ref() {
        // `libsOnly + kernel = null` keeps just the userspace driver
        // — the kernel module is loaded by the host's running kernel.
        let _ = writeln!(out, "    (");
        let _ = writeln!(out, "      (nvidiaPackages.mkDriver {{");
        let _ = writeln!(out, "        version = \"{}\";", nv.version);
        let _ = writeln!(out, "        sha256_64bit = \"{}\";", nv.sha256_64bit);
        let _ = writeln!(out, "        sha256_aarch64 = \"\";");
        let _ = writeln!(out, "        settingsSha256 = \"\";");
        let _ = writeln!(out, "        persistencedSha256 = \"\";");
        let _ = writeln!(out, "      }}).override");
        let _ = writeln!(out, "      {{");
        let _ = writeln!(out, "        libsOnly = true;");
        let _ = writeln!(out, "        kernel = null;");
        let _ = writeln!(out, "      }}");
        let _ = writeln!(out, "    )");
    }

    out.push_str("  ];\n");
    out.push_str("}\n");

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::Driver;

    #[test]
    fn mesa_renders_without_nvidia_block() {
        let recipe = FarmRecipe::from_driver(&Driver::Mesa);
        let out = render(&recipe);
        assert!(out.contains("config.allowUnfree = true;"));
        assert!(!out.contains("acceptLicense"));
        assert!(!out.contains("nvidiaPackages"));
        assert!(out.contains("    mesa\n"));
        assert!(out.contains("    mesa.opencl\n"));
        assert!(out.contains("    ocl-icd\n"));
        assert!(!out.contains("nvidia-vaapi-driver"));
    }

    #[test]
    fn nvidia_renders_with_mkdriver_block_and_version() {
        let recipe = FarmRecipe::from_driver(&Driver::Nvidia("535.183.01".into()));
        let out = render(&recipe);
        assert!(out.contains("config.nvidia.acceptLicense = true;"));
        assert!(out.contains("inherit (pkgs.linuxPackages) nvidiaPackages;"));
        assert!(out.contains("    nvidia-vaapi-driver\n"));
        assert!(out.contains("version = \"535.183.01\";"));
        assert!(
            out.contains("sha256_64bit = \"\";"),
            "hash is empty by default"
        );
        assert!(out.contains("libsOnly = true;"));
        assert!(out.contains("kernel = null;"));
    }

    #[test]
    fn nvidia_hash_substitutes_into_mkdriver() {
        let mut recipe = FarmRecipe::from_driver(&Driver::Nvidia("570.133.07".into()));
        if let Some(nv) = recipe.nvidia.as_mut() {
            nv.sha256_64bit = "sha256-LUPmTFgb5e9VTemIixqpADfvbUX1QoTT2dztwI3E3CY=".into();
        }
        let out = render(&recipe);
        assert!(
            out.contains("sha256_64bit = \"sha256-LUPmTFgb5e9VTemIixqpADfvbUX1QoTT2dztwI3E3CY=\";")
        );
    }
}
