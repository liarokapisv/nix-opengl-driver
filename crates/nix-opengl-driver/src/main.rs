mod build;
mod cli;
mod detect;
mod hash_store;
mod host_nvidia;
mod service;
mod state;
mod tmpfiles;
mod utils;

use anyhow::bail;
use anyhow::Context as _;
use anyhow::Result;
use clap::Parser;
use detect::Driver;
use log::info;
use std::fs;
use std::path::{Path, PathBuf};
use utils::pin_store_path;

fn main() -> Result<()> {
    env_logger::init();
    let cli = cli::Cli::parse();

    match cli.cmd {
        cli::Commands::Status => {
            if cli.host_nvidia {
                println!("Detected driver: HostNvidia");
            } else {
                let d = cli.resolve_driver()?;
                println!("Detected driver: {:?}", d);
            }
            if let Some(s) = state::State::load() {
                println!("Active driver: {}", s.detected);
                println!("Active path:   {}", s.active);
                println!("Last sync:     {}", s.last_sync);
            } else {
                println!("Active driver: <none> (run `nix-opengl-driver sync`)");
            }
        }
        cli::Commands::Driver => {
            if cli.host_nvidia {
                println!("HostNvidia");
            } else {
                println!("{:?}", cli.resolve_driver()?);
            }
        }
        cli::Commands::Code => {
            if cli.host_nvidia {
                bail!(
                    "--host-nvidia does not produce a Nix expression; the farm is \
                     assembled at runtime from host paths. Use `build` or `sync` instead."
                );
            }
            let nix_expr = if let Some(path) = cli.expr_file.as_deref() {
                fs::read_to_string(path)
                    .with_context(|| format!("reading --expr-file {}", path.display()))?
            } else {
                let d = cli.resolve_driver()?;
                if cli.resolve_hashes {
                    match &d {
                        Driver::Nvidia(_) => {
                            let sha = build::resolve_hash(&d, cli.quiet)
                                .context("resolving NVIDIA hash for --resolve-hashes")?;
                            build::render_nix_expr(&d, Some(&sha))?
                        }
                        _ => build::render_nix_expr(&d, None)?,
                    }
                } else {
                    build::render_nix_expr(&d, None)?
                }
            };
            println!("{}", nix_expr);
        }
        cli::Commands::Build => {
            if cli.host_nvidia {
                let dst = host_farm_path(&cli);
                let farm = host_nvidia::assemble(&dst)?;
                print_host_farm_summary(&farm);
                println!("{}", farm.root.display());
            } else {
                let p = if let Some(path) = cli.expr_file.as_deref() {
                    build::build_from_expr_file(path, cli.quiet)?
                } else {
                    let d = cli.resolve_driver()?;
                    build::build_farm(&d, cli.quiet)?
                };
                println!("{}", p.display());
            }
        }
        cli::Commands::Sync => {
            if cli.host_nvidia {
                let dst = host_farm_path(&cli);
                let farm = host_nvidia::assemble(&dst)?;
                state::State::save_with_detected("HostNvidia", &farm.root)
                    .context("writing state for host-nvidia sync")?;
                print_host_farm_summary(&farm);
                println!("Synced host-NVIDIA farm: {}", farm.root.display());
            } else {
                let (d, p) = if let Some(path) = cli.expr_file.as_deref() {
                    // For --expr-file we don't have a Driver to record. Stash the
                    // expression's filename via Driver::Mesa as a placeholder; the
                    // state file just needs *something* for display purposes.
                    let p = build::build_from_expr_file(path, cli.quiet)?;
                    (Driver::Mesa, p)
                } else {
                    let d = cli.resolve_driver()?;
                    let p = build::build_farm(&d, cli.quiet)?;
                    (d, p)
                };
                info!("Updating GC root");
                pin_store_path(&p.to_string_lossy(), state::GCROOT_SYMLINK)
                    .context("updating state file gc root")?;
                state::State::save(&d, &p)?;
                println!("Synced: {}", p.display());
            }
        }
        cli::Commands::State => {
            // Prefer the primary state file, otherwise the backup
            let path = if Path::new(state::STATE_FILE).exists() {
                state::STATE_FILE
            } else if Path::new(state::STATE_BAK).exists() {
                eprintln!("primary state missing, reading backup");
                state::STATE_BAK
            } else {
                eprintln!(
                    "no state file found at {} or {}",
                    state::STATE_FILE,
                    state::STATE_BAK
                );
                std::process::exit(1);
            };

            let data = fs::read_to_string(path).unwrap_or_else(|e| {
                eprintln!("failed to read {}: {}", path, e);
                std::process::exit(1);
            });
            println!("{}", data);
        }
        cli::Commands::Tmpfiles => {
            tmpfiles::print_rule(cli.output_dir.as_deref());
        }
        cli::Commands::TmpfilesInstall => {
            tmpfiles::install_rule(cli.output_dir.as_deref())?;
            let target = cli
                .output_dir
                .as_deref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| tmpfiles::DEFAULT_RUN_SYMLINK.into());
            println!("Installed tmpfiles.d rule and populated {target}");
        }
        cli::Commands::TmpfilesUninstall => {
            tmpfiles::uninstall_rule().context("uninstalling tmpfiles rule")?;
            println!("Uninstalled tmpfiles rule");
        }
        cli::Commands::Service => service::print_service().context("printing systemd service")?,
        cli::Commands::ServiceInstall => {
            service::install_service(cli.quiet).context("installing systemd service")?;
        }
        cli::Commands::ServiceUninstall => {
            service::uninstall_service().context("uninstalling systemd service")?;
        }
        cli::Commands::Install => {
            tmpfiles::install_rule(cli.output_dir.as_deref())
                .context("installing tmpfiles rule")?;
            service::install_service(cli.quiet).context("installing systemd service")?;
            println!("Installed tmpfiles.d rule, service file and populated runtime symlink");
        }
        cli::Commands::Uninstall => {
            use std::io::ErrorKind;
            // files to remove (gcroot, state, backup rule)
            let paths = [state::GCROOT_SYMLINK, state::STATE_FILE, state::STATE_BAK];
            for &path in &paths {
                match fs::remove_file(path) {
                    Ok(()) => {}
                    Err(e) => match e.kind() {
                        ErrorKind::NotFound => continue,
                        ErrorKind::PermissionDenied => {
                            eprintln!("Failed to remove {}: {}", path, e);
                            std::process::exit(1);
                        }
                        _ => return Err(e.into()),
                    },
                }
            }
            service::uninstall_service().context("uninstalling systemd service")?;
            tmpfiles::uninstall_rule().context("uninstalling tmpfiles rule")?;
            println!("Uninstalled gc-root, state, tmpfiles rule and service");
        }
        cli::Commands::HashStore => {
            hash_store::print_store().context("printing hash store")?;
        }
        cli::Commands::VerifyHostNvidia { source, out } => {
            let farm_root = match out {
                Some(p) => p,
                None => tempfile::TempDir::new()
                    .context("creating tempdir for verification farm")?
                    .keep(),
            };
            let report = host_nvidia::verify_against_source(&source, &farm_root)
                .with_context(|| {
                    format!("verifying against source {}", source.display())
                })?;

            println!("source: {}", source.display());
            println!("farm:   {}", farm_root.display());
            println!();
            println!("source libs ({}):", report.source_libs.len());
            for l in &report.source_libs {
                println!("  {l}");
            }
            println!("farm libs ({}):", report.farm_libs.len());
            for l in &report.farm_libs {
                println!("  {l}");
            }
            println!("manifests ({}):", report.manifests.len());
            for m in &report.manifests {
                println!("  {m}");
            }

            if !report.uncovered_nvidia_libs.is_empty() {
                println!(
                    "uncovered NVIDIA-looking libs ({}, not yet in LIB_PATTERNS):",
                    report.uncovered_nvidia_libs.len()
                );
                for l in &report.uncovered_nvidia_libs {
                    println!("  ? {l}");
                }
            }

            if !report.is_clean() {
                eprintln!();
                if !report.missing_in_farm.is_empty() {
                    eprintln!(
                        "FAIL: {} library(ies) matched a pattern but didn't reach the farm \
                         (likely an internal bug in `assemble_with`):",
                        report.missing_in_farm.len()
                    );
                    for l in &report.missing_in_farm {
                        eprintln!("  - {l}");
                    }
                }
                if !report.uncovered_nvidia_libs.is_empty() {
                    eprintln!(
                        "FAIL: {} NVIDIA-looking library(ies) in source aren't covered by \
                         LIB_PATTERNS (add them to `host_nvidia::LIB_PATTERNS`):",
                        report.uncovered_nvidia_libs.len()
                    );
                    for l in &report.uncovered_nvidia_libs {
                        eprintln!("  ? {l}");
                    }
                }
                std::process::exit(1);
            }
            println!();
            println!("OK: farm covers every NVIDIA library in source");
        }
        cli::Commands::VerifyBuildTimeNvidia { version, reference } => {
            // 1. Build the nixpkgs farm for this version. resolve_hash
            //    + build_farm handle the two-phase hash-discovery flow.
            let driver = Driver::Nvidia(version.clone());
            info!("Building nixpkgs farm for NVIDIA {version}");
            let nixpkgs_farm = build::build_farm(&driver, cli.quiet)
                .with_context(|| format!("building nixpkgs farm for NVIDIA {version}"))?;
            let nixpkgs_lib_dir = nixpkgs_farm.join("lib");

            // 2. Run the diff against the supplied .run-extracted dir.
            let report = host_nvidia::verify_build_time(&version, &nixpkgs_lib_dir, &reference)
                .with_context(|| {
                    format!(
                        "diffing nixpkgs farm {} vs .run reference {}",
                        nixpkgs_lib_dir.display(),
                        reference.display()
                    )
                })?;

            // 3. Print the report.
            println!("driver:  {}", report.version);
            println!("nixpkgs: {}", nixpkgs_lib_dir.display());
            println!("ref:     {}", reference.display());
            println!();
            println!("nixpkgs farm libs ({}):", report.nixpkgs_libs.len());
            for s in &report.nixpkgs_libs {
                println!("  {s}");
            }
            println!(".run reference libs ({}):", report.run_libs.len());
            for s in &report.run_libs {
                println!("  {s}");
            }
            println!("common ({}):", report.common.len());
            println!(
                "deleted-by-nixpkgs (expected per DENYLIST, {}):",
                report.run_only_expected.len()
            );
            for s in &report.run_only_expected {
                println!("  - {s}");
            }

            if !report.is_clean() {
                eprintln!();
                if !report.run_only_unexpected.is_empty() {
                    eprintln!(
                        "FAIL: {} lib(s) in .run reference but missing from nixpkgs farm \
                         AND not on DENYLIST — either a new lib nixpkgs's mkDriver \
                         dropped silently, or DENYLIST is missing an entry:",
                        report.run_only_unexpected.len()
                    );
                    for s in &report.run_only_unexpected {
                        eprintln!("  ? {s}");
                    }
                }
                if !report.nixpkgs_only.is_empty() {
                    eprintln!(
                        "FAIL: {} lib(s) in nixpkgs farm that aren't in NVIDIA's .run \
                         release — nixpkgs is synthesising libs unexpectedly:",
                        report.nixpkgs_only.len()
                    );
                    for s in &report.nixpkgs_only {
                        eprintln!("  + {s}");
                    }
                }
                std::process::exit(1);
            }
            println!();
            println!(
                "OK: nixpkgs farm matches .run reference (every difference is a \
                 builder.sh deletion expected by DENYLIST)"
            );
        }
    }

    Ok(())
}

/// Pick the on-disk location for the assembled host-NVIDIA farm.
/// `--output-dir` overrides; otherwise we default to the same path the
/// runtime symlink occupies (`/run/opengl-driver`). For `--host-nvidia`
/// the farm is materialized directly at that path instead of via a
/// `/nix/store/...` symlink, because there is no nix-built derivation
/// to point at.
fn host_farm_path(cli: &cli::Cli) -> PathBuf {
    cli.output_dir
        .clone()
        .unwrap_or_else(|| PathBuf::from(tmpfiles::DEFAULT_RUN_SYMLINK))
}

fn print_host_farm_summary(farm: &host_nvidia::HostFarm) {
    eprintln!(
        "host-NVIDIA farm: {} libs, {} manifests{}",
        farm.n_libs,
        farm.n_manifests,
        if farm.patchelf_ran {
            ""
        } else {
            " (warning: patchelf unavailable; transitive deps may not resolve)"
        }
    );
}
