use crate::detect::Driver;
use crate::hash_store::HashStore;
use anyhow::{bail, Context, Result};
use handlebars::Handlebars;
use regex::Regex;
use serde::Serialize;
use std::{
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Stdio},
};
use tempfile::TempDir;

/// Render the Nix expression from our Handlebars templates.
pub fn render_nix_expr(driver: &Driver, hash: Option<&str>) -> Result<String> {
    let mesa_tpl = include_str!("../templates/nix-opengl-driver.mesa.nix.in");
    let nvidia_tpl = include_str!("../templates/nix-opengl-driver.nvidia.nix.in");

    let mut hb = Handlebars::new();
    hb.register_template_string("mesa", mesa_tpl)?;
    hb.register_template_string("nvidia", nvidia_tpl)?;

    let sha256 = hash.unwrap_or("");
    let version = if let Driver::Nvidia(v) = driver {
        v.as_str()
    } else {
        ""
    };

    Ok(match driver {
        Driver::Nvidia(_) => {
            #[derive(Serialize)]
            struct Substitutions<'a> {
                version: &'a str,
                sha256: &'a str,
            }

            let subs = Substitutions { version, sha256 };
            hb.render("nvidia", &subs)?
        }
        Driver::Mesa => hb.render("mesa", &())?,
    })
}

/// Write `default.nix` into `dir` using our renderer.
fn write_nix_expr(dir: &Path, driver: &Driver, hash: Option<&str>) -> Result<()> {
    let expr = render_nix_expr(driver, hash)?;
    fs::write(dir.join("default.nix"), expr)?;
    Ok(())
}

fn run_nix(dir: &Path, quiet: bool) -> Result<(ExitStatus, String)> {
    let mut child = Command::new("nix")
        .args(["build", "-f", dir.to_str().unwrap(), "-o", "result"])
        .current_dir(dir)
        .stdout(if !quiet {
            Stdio::inherit()
        } else {
            Stdio::null()
        })
        .stderr(Stdio::piped())
        .spawn()
        .context("spawning `nix build`")?;

    let mut stderr_buf = String::new();
    if let Some(stderr) = child.stderr.take() {
        let mut reader = BufReader::new(stderr);
        let mut line = String::new();
        while reader.read_line(&mut line)? > 0 {
            eprint!("{line}");
            stderr_buf.push_str(&line);
            line.clear();
        }
    }

    let status = child.wait().context("waiting on nix build")?;
    Ok((status, stderr_buf))
}

fn extract_hash(s: &str) -> Option<String> {
    let re = Regex::new(r"got:\s*(sha256-[A-Za-z0-9+/=]+)").unwrap();
    let cap = re.captures(s)?;
    Some(cap[1].to_string())
}

pub fn resolve_hash(driver: &Driver, quiet: bool) -> Result<String> {
    if let Driver::Nvidia(ver) = driver {
        let mut store = HashStore::load()?;
        // 1) If we already know this version → return it
        if let Some(old) = store.get(ver) {
            return Ok(old.clone());
        }
        // 2) Else do the two-phase Nix run as before…
        let tmp = TempDir::new().context("creating tempdir")?;
        let dir = tmp.path();
        write_nix_expr(dir, driver, None)?;
        let (status, stderr) = run_nix(dir, quiet)?;
        if status.success() {
            return Ok(String::new());
        }
        let hash = extract_hash(&stderr).context("could not find sha256 in Nix output")?;

        // 3) Persist it before returning
        store.insert(ver, &hash)?;
        return Ok(hash);
    }
    // Not NVIDIA → no hash
    Ok(String::new())
}

pub fn build_farm(driver: &Driver, quiet: bool) -> Result<PathBuf> {
    let tmp = TempDir::new().context("creating tempdir")?;
    let dir = tmp.path();

    // 1) figure out the real hash (or "")
    let sha = resolve_hash(driver, quiet).context("resolving hash before building")?;

    // 2) write expression with real hash
    write_nix_expr(dir, driver, Some(&sha))?;

    // 3) build with live progress
    let (status, stderr) = run_nix(dir, quiet)?;
    if !status.success() {
        bail!("`nix build` failed:\n{stderr}");
    }

    // 4) return the canonicalized result link
    fs::canonicalize(dir.join("result")).context("resolving result")
}

/// Build a farm from a user-supplied Nix expression file. Skips the template
/// generator and the NVIDIA hash resolver — the caller is responsible for
/// supplying a self-contained expression.
pub fn build_from_expr_file(expr_path: &Path, quiet: bool) -> Result<PathBuf> {
    let tmp = TempDir::new().context("creating tempdir")?;
    let dir = tmp.path();

    let expr = fs::read_to_string(expr_path)
        .with_context(|| format!("reading --expr-file {}", expr_path.display()))?;
    fs::write(dir.join("default.nix"), expr).context("writing default.nix to tempdir")?;

    let (status, stderr) = run_nix(dir, quiet)?;
    if !status.success() {
        bail!("`nix build` from {} failed:\n{stderr}", expr_path.display());
    }
    fs::canonicalize(dir.join("result")).context("resolving result")
}

#[cfg(test)]
mod tests {
    // Note this useful idiom: importing names from outer (for mod tests) scope.
    use super::*;

    #[test]
    fn hash_is_properly_extracted() {
        const OUTPUT: &str = r#"
building '/nix/store/09x2dbx2mb0chnr02rg6fg48fphm8s44-intel-ocl-5.0-63503.drv'...
error: hash mismatch in fixed-output derivation '/nix/store/0sv2pvsyilwvi488kkjw6mbx6h8sv4yv-NVIDIA-Linux-x86_64-570.133.07.run.drv':
         specified: sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=
            got:    sha256-LUPmTFgb5e9VTemIixqpADfvbUX1QoTT2dztwI3E3CY=
error: 1 dependencies of derivation '/nix/store/d15fr4ik98n677hri556aqwkds0cz6sb-nvidia-x11-570.133.07.drv' failed to build
        "#;

        assert_eq!(
            extract_hash(OUTPUT).as_deref(),
            Some("sha256-LUPmTFgb5e9VTemIixqpADfvbUX1QoTT2dztwI3E3CY=")
        );
    }

    #[test]
    fn mesa_template_renders_with_core_packages() {
        let out = render_nix_expr(&Driver::Mesa, None).expect("renders");
        assert!(
            out.contains("mesa"),
            "Mesa render is missing `mesa`:\n{out}"
        );
        assert!(
            out.contains("vulkan-loader"),
            "Mesa render is missing vulkan-loader:\n{out}"
        );
        assert!(
            out.contains("libglvnd"),
            "Mesa render is missing libglvnd:\n{out}"
        );
        assert!(
            out.contains("ocl-icd"),
            "Mesa render is missing ocl-icd (libOpenCL.so.1 provider):\n{out}"
        );
        assert!(
            !out.contains("nvidiaPackages.mkDriver"),
            "Mesa render should not include NVIDIA driver block:\n{out}"
        );
    }

    #[test]
    fn nvidia_build_time_template_substitutes_version_and_hash() {
        let driver = Driver::Nvidia("570.86.16".into());
        let out = render_nix_expr(&driver, Some("sha256-deadbeef")).expect("renders");
        assert!(
            out.contains("570.86.16"),
            "NVIDIA render missing version:\n{out}"
        );
        assert!(
            out.contains("sha256-deadbeef"),
            "NVIDIA render missing supplied hash:\n{out}"
        );
        assert!(
            out.contains("nvidiaPackages.mkDriver"),
            "NVIDIA render missing mkDriver call:\n{out}"
        );
        assert!(
            out.contains("libsOnly = true"),
            "NVIDIA render should request libsOnly:\n{out}"
        );
    }

    #[test]
    fn nvidia_render_without_hash_leaves_placeholder_empty() {
        let driver = Driver::Nvidia("550.142".into());
        let out = render_nix_expr(&driver, None).expect("renders");
        assert!(out.contains("550.142"));
        // Hash placeholder rendered as an empty quoted string when caller didn't
        // resolve — this is the path used by `code` without --resolve-hashes.
        assert!(
            out.contains("sha256_64bit = \"\""),
            "NVIDIA render should leave sha256_64bit empty when no hash supplied:\n{out}"
        );
    }
}
