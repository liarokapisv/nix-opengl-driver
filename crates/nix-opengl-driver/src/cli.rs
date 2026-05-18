use crate::detect::{self, Driver};
use anyhow::{bail, Result};
use clap::{ArgGroup, Parser, Subcommand};
use std::path::PathBuf;

/// Manage the Nix-based OpenGL driver symlink farm
#[derive(Parser, Debug)]
#[command(author, version, about)]
#[command(group(
    ArgGroup::new("mode")
        .args(&["mesa", "nvidia_build_time", "nvidia_host_detector", "host_nvidia",
                "force_mesa", "force_nvidia"])
        .multiple(false)
))]
pub struct Cli {
    /// Suppress `nix build` progress on stdout (build/sync only;
    /// interrogative commands always print their result)
    #[arg(long)]
    pub quiet: bool,

    /// Force the Mesa software stack regardless of host detection.
    #[arg(long, group = "mode")]
    pub mesa: bool,

    /// Force NVIDIA with the given pinned nixpkgs driver version
    /// (skips host detection; uses `nvidiaPackages.mkDriver`).
    #[arg(long, value_name = "VERSION", group = "mode")]
    pub nvidia_build_time: Option<String>,

    /// Use the host detector: read /proc/driver/nvidia/version, build a
    /// nixpkgs NVIDIA farm pinned to that version. Errors if NVIDIA is
    /// not present on the host. This is the same as the default auto-detect
    /// path on an NVIDIA host, but the explicit flag fails loudly on Mesa
    /// hosts instead of silently falling back.
    #[arg(long, group = "mode")]
    pub nvidia_host_detector: bool,

    /// Assemble the farm from host-bind-mounted NVIDIA artifacts
    /// (nvidia-container-toolkit / CDI runtime mode). Does not build a
    /// nixpkgs-derived farm; scans the host's `/usr/lib*` for NVIDIA
    /// userspace, copies into the farm with patchelf-rewritten RUNPATHs,
    /// and symlinks ICD/EGL/OpenCL manifests.
    #[arg(long, group = "mode")]
    pub host_nvidia: bool,

    /// Deprecated alias for `--mesa`. Hidden from help.
    #[arg(long = "force-mesa", group = "mode", hide = true)]
    pub force_mesa: bool,

    /// Deprecated alias for `--nvidia-build-time`. Hidden from help.
    #[arg(
        long = "force-nvidia",
        value_name = "VERSION",
        group = "mode",
        hide = true
    )]
    pub force_nvidia: Option<String>,

    /// Override the default `/run/opengl-driver` target path. Affects
    /// the tmpfiles rule that creates the runtime symlink.
    #[arg(long, value_name = "PATH")]
    pub output_dir: Option<PathBuf>,

    /// Bypass the built-in template generator and feed the supplied Nix
    /// expression file straight to `nix build`. The `code` subcommand
    /// will print the file contents verbatim.
    #[arg(long, value_name = "PATH")]
    pub expr_file: Option<PathBuf>,

    /// Resolve real NVIDIA hashes for `code` output (build/sync
    /// always resolve regardless of this flag)
    #[arg(long)]
    pub resolve_hashes: bool,

    #[command(subcommand)]
    pub cmd: Commands,
}

impl Cli {
    /// Resolve the user's flag combination into a concrete `Driver`.
    ///
    /// Driver-mode flags are mutually exclusive (enforced by clap). When
    /// none are set, falls back to auto-detection via `/proc/driver/nvidia/version`.
    pub fn resolve_driver(&self) -> Result<Driver> {
        if self.mesa || self.force_mesa {
            Ok(Driver::Mesa)
        } else if let Some(ver) = self
            .nvidia_build_time
            .as_ref()
            .or(self.force_nvidia.as_ref())
        {
            Ok(Driver::Nvidia(ver.clone()))
        } else if self.host_nvidia {
            // --host-nvidia takes a completely different code path
            // (`host_nvidia::assemble`) and never reaches the
            // template/nix-build pipeline that consumes a Driver. The
            // caller in main.rs checks `cli.host_nvidia` and dispatches
            // before reaching `resolve_driver`; this branch exists to
            // give a clear error if any future caller forgets to.
            bail!(
                "--host-nvidia does not resolve to a Driver; \
                 dispatch via host_nvidia::assemble in main.rs instead"
            )
        } else if self.nvidia_host_detector {
            match detect::detect_driver()? {
                Driver::Nvidia(v) => Ok(Driver::Nvidia(v)),
                Driver::Mesa => bail!(
                    "--nvidia-host-detector specified but /proc/driver/nvidia/version is absent"
                ),
            }
        } else {
            detect::detect_driver()
        }
    }
}

#[derive(Subcommand, Debug)]
#[non_exhaustive]
pub enum Commands {
    /// Show detected vs active driver and last sync info
    Status,

    /// Show only the detected (auto- or forced) driver
    Driver,

    /// Print the Nix expression for the symlink farm
    Code,

    /// Build the symlink farm (prints store path; does not switch)
    Build,

    /// Build and switch the active symlink to the newly built farm
    Sync,

    /// Print the tmpfiles.d rule for `/run/opengl-driver`
    Tmpfiles,

    /// Install & apply the tmpfiles.d rule (creates `/run/opengl-driver`)
    TmpfilesInstall,

    /// Remove the tmpfiles.d rule.
    TmpfilesUninstall,

    /// Print the systemd oneshot service unit to stdout
    Service,

    /// Install & enable the systemd oneshot service
    ServiceInstall,

    /// Disable & remove the systemd oneshot service
    ServiceUninstall,

    /// Install both the tmpfiles rule (and apply it) and the on-boot sync service
    Install,

    /// Uninstall all state, GC-root, tmpfiles rule, and service
    Uninstall,

    /// Dump the raw JSON state file (or its backup)
    State,

    /// Dump the persisted NVIDIA version→hash map
    HashStore,

    /// Assemble a `--host-nvidia`-style farm against an explicit source
    /// tree (e.g. the output of `dpkg-deb -x` on Ubuntu's
    /// `libnvidia-*.deb` family) and report any NVIDIA libraries that
    /// were present in the source but missing from the produced farm.
    /// Exits non-zero on a non-empty diff.
    VerifyHostNvidia {
        /// Root directory laid out like a filesystem (`./usr/lib/...`,
        /// `./usr/share/...`, `./usr/bin/...`). Use `dpkg-deb -x <deb>
        /// <dir>` for one or more NVIDIA .debs, then point `--source`
        /// at `<dir>`.
        #[arg(long)]
        source: PathBuf,
        /// Where to assemble the comparison farm. Default: tempdir.
        #[arg(long)]
        out: Option<PathBuf>,
    },

    /// Build the nixpkgs build-time NVIDIA farm at a pinned version
    /// and diff its library set against the canonical `.run`-installer
    /// extraction at the same version. Catches drift between nixpkgs's
    /// `nvidiaPackages.mkDriver` and NVIDIA's official release.
    /// Exits non-zero if the nixpkgs farm omits libs that aren't on the
    /// DENYLIST, or synthesises libs not in NVIDIA's release.
    VerifyBuildTimeNvidia {
        /// NVIDIA driver version to build (e.g. `575.64.05`). The
        /// matching `.run` installer must be available at the URL
        /// referenced by `--reference`.
        #[arg(long, value_name = "VERSION")]
        version: String,
        /// Directory containing the canonical `.run`-installer
        /// extraction for the same version (raw output of
        /// `sh NVIDIA-Linux-x86_64-<VER>.run --extract-only --target
        /// <DIR>`).
        #[arg(long, value_name = "DIR")]
        reference: PathBuf,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(argv: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(std::iter::once(&"nix-opengl-driver").chain(argv).copied())
    }

    #[test]
    fn parses_mesa_flag() {
        let cli = parse(&["--mesa", "code"]).expect("parses");
        assert!(cli.mesa);
        assert!(cli.nvidia_build_time.is_none());
    }

    #[test]
    fn parses_nvidia_build_time_with_version() {
        let cli = parse(&["--nvidia-build-time", "570.86.16", "code"]).expect("parses");
        assert_eq!(cli.nvidia_build_time.as_deref(), Some("570.86.16"));
    }

    #[test]
    fn parses_nvidia_host_detector_flag() {
        let cli = parse(&["--nvidia-host-detector", "code"]).expect("parses");
        assert!(cli.nvidia_host_detector);
    }

    #[test]
    fn parses_host_nvidia_flag() {
        let cli = parse(&["--host-nvidia", "code"]).expect("parses");
        assert!(cli.host_nvidia);
    }

    #[test]
    fn parses_output_dir() {
        let cli = parse(&["--output-dir", "/tmp/farm", "tmpfiles"]).expect("parses");
        assert_eq!(
            cli.output_dir.as_deref().map(|p| p.to_str().unwrap()),
            Some("/tmp/farm")
        );
    }

    #[test]
    fn parses_expr_file() {
        let cli = parse(&["--expr-file", "/tmp/expr.nix", "code"]).expect("parses");
        assert_eq!(
            cli.expr_file.as_deref().map(|p| p.to_str().unwrap()),
            Some("/tmp/expr.nix")
        );
    }

    #[test]
    fn deprecated_force_mesa_still_accepted() {
        let cli = parse(&["--force-mesa", "code"]).expect("parses");
        assert!(cli.force_mesa);
        assert!(matches!(cli.resolve_driver().unwrap(), Driver::Mesa));
    }

    #[test]
    fn deprecated_force_nvidia_still_accepted() {
        let cli = parse(&["--force-nvidia", "550.x", "code"]).expect("parses");
        assert_eq!(cli.force_nvidia.as_deref(), Some("550.x"));
        match cli.resolve_driver().unwrap() {
            Driver::Nvidia(v) => assert_eq!(v, "550.x"),
            Driver::Mesa => panic!("expected NVIDIA driver"),
        }
    }

    #[test]
    fn mutual_exclusion_mesa_vs_nvidia_build_time() {
        let err =
            parse(&["--mesa", "--nvidia-build-time", "550.x", "code"]).expect_err("clap rejects");
        // clap's error doesn't have a stable enum we can match against in this
        // version cleanly — assert by message fragment.
        let msg = err.to_string();
        assert!(
            msg.contains("cannot be used with") || msg.contains("the argument"),
            "unexpected clap error: {msg}"
        );
    }

    #[test]
    fn mutual_exclusion_old_and_new_flags() {
        let err = parse(&["--mesa", "--force-nvidia", "550.x", "code"]).expect_err("clap rejects");
        let _ = err; // clap message phrasing varies; success here is just "did not parse".
    }

    #[test]
    fn resolve_driver_mesa() {
        let cli = parse(&["--mesa", "code"]).unwrap();
        assert!(matches!(cli.resolve_driver().unwrap(), Driver::Mesa));
    }

    #[test]
    fn resolve_driver_nvidia_build_time() {
        let cli = parse(&["--nvidia-build-time", "560.35.03", "code"]).unwrap();
        match cli.resolve_driver().unwrap() {
            Driver::Nvidia(v) => assert_eq!(v, "560.35.03"),
            Driver::Mesa => panic!("expected NVIDIA"),
        }
    }

    #[test]
    fn resolve_driver_host_nvidia_routes_through_main() {
        // --host-nvidia does NOT resolve to a Driver. main.rs checks
        // `cli.host_nvidia` and dispatches to `host_nvidia::assemble`
        // before reaching `resolve_driver`. If a future caller forgets
        // and calls `resolve_driver` anyway, it returns a loud error
        // pointing at the right place rather than silently misclassifying.
        let cli = parse(&["--host-nvidia", "code"]).unwrap();
        let err = cli
            .resolve_driver()
            .expect_err("doesn't resolve to a Driver");
        assert!(
            err.to_string().contains("host_nvidia::assemble"),
            "expected dispatch-hint message, got: {err}"
        );
    }
}
