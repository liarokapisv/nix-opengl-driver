use crate::state::GCROOT_SYMLINK;
use anyhow::{bail, Context as _, Result};
use std::{fs, io::ErrorKind, path::Path, process::Command};

/// Default runtime path nixpkgs binaries expect (baked into RUNPATH).
pub const DEFAULT_RUN_SYMLINK: &str = "/run/opengl-driver";
pub const TMPFILES_CONF: &str = "/etc/tmpfiles.d/nix-opengl-driver.conf";

/// Resolve the target symlink path, honoring an optional override.
fn target_path(override_path: Option<&Path>) -> String {
    override_path
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| DEFAULT_RUN_SYMLINK.to_string())
}

/// Print the tmpfiles.d rule. Optional `override_path` substitutes for
/// the default `/run/opengl-driver` target.
pub fn print_rule(override_path: Option<&Path>) {
    let target = target_path(override_path);
    println!("L {target} - - - - {GCROOT_SYMLINK}");
}

/// Install `/etc/tmpfiles.d/nix-opengl-driver.conf`. Optional override
/// substitutes for the default runtime symlink path.
pub fn install_rule(override_path: Option<&Path>) -> Result<()> {
    let target = target_path(override_path);
    let rule = format!("L {target} - - - - {GCROOT_SYMLINK}\n");
    fs::write(TMPFILES_CONF, rule)
        .with_context(|| format!("writing tmpfiles rule to {TMPFILES_CONF}"))?;
    println!("Installed tmpfiles.d rule.");
    Command::new("systemd-tmpfiles")
        .args(["--create", "/etc/tmpfiles.d/nix-opengl-driver.conf"])
        .status()
        .context("applying tmpfiles rule")?;
    println!("{target} is now populated.");
    Ok(())
}

/// Uninstall the tmpfiles rule **and** remove the runtime symlink
pub fn uninstall_rule() -> Result<()> {
    // 1) remove the tmpfiles configuration
    match fs::remove_file(TMPFILES_CONF) {
        Ok(()) => {}
        Err(e) => match e.kind() {
            ErrorKind::NotFound => {} // already gone
            ErrorKind::PermissionDenied => {
                bail!("permission denied removing {}: {}", TMPFILES_CONF, e)
            }
            _ => return Err(e).context("removing tmpfiles config"),
        },
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn target_path_defaults_to_run_opengl_driver() {
        assert_eq!(target_path(None), "/run/opengl-driver");
    }

    #[test]
    fn target_path_honors_override() {
        let p = PathBuf::from("/var/tmp/farm-A");
        assert_eq!(target_path(Some(&p)), "/var/tmp/farm-A");
    }
}
