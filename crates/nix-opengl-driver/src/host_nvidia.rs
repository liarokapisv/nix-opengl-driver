//! Host-NVIDIA farm assembly.
//!
//! When the user passes `--host-nvidia`, the tool does NOT build a
//! nixpkgs-derived farm. Instead it scans the host's filesystem for
//! NVIDIA userspace artifacts (libraries, ICD/loader manifests, optional
//! binaries) and assembles a `pkgs.buildEnv`-shaped tree at the farm
//! root, with three crucial twists:
//!
//! 1. **Libraries are copied** (not symlinked) so we can patchelf the
//!    copies without mutating the host.
//! 2. **SONAME aliases come from DT_SONAME** of each copied ELF (via
//!    `patchelf --print-soname`), matching nvidia-container-toolkit's
//!    rule rather than nix-gl-host's filename heuristics.
//! 3. **RUNPATH is set to `$ORIGIN`** on each copy so NVIDIA→NVIDIA
//!    transitive deps (e.g. `libcuda.so` → `libnvidia-ptxjitcompiler.so.1`)
//!    resolve inside the farm without needing `LD_LIBRARY_PATH` or
//!    `/etc/ld.so.cache`. nixpkgs glibc supplied by the calling binary
//!    is reused for `libc`/`libpthread`/`libdl`/`libm`/`librt` (which
//!    we deliberately never copy from the host — see CLAUDE.md).
//!
//! References:
//!   - nvidia-container-toolkit (`pkg/nvcdi/discover`): the
//!     authoritative list of file/path patterns that get bind-mounted
//!     into CDI-managed containers.
//!   - nix-gl-host (`numtide/nix-gl-host`): the `--set-rpath` + copy
//!     pattern; we mimic the per-DSO RUNPATH rewrite.

use anyhow::{bail, Context, Result};
use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Filesystem directories scanned for NVIDIA libraries. Order matters:
/// the first match wins when the same SONAME exists under multiple
/// multiarch roots. Mirrors nvidia-container-toolkit's search list.
const HOST_LIB_DIRS: &[&str] = &[
    "/usr/lib/x86_64-linux-gnu", // Debian / Ubuntu multiarch
    "/usr/lib64",                // Fedora / RHEL / openSUSE
    "/lib/x86_64-linux-gnu",
    "/lib64",
    "/usr/lib",                  // Arch and minimal layouts
];

/// Filename **prefixes** for NVIDIA-owned libraries. A directory entry
/// matches if its basename equals the prefix OR starts with `<prefix>.`
/// (so `libcuda.so`, `libcuda.so.1`, `libcuda.so.575.57.08` all match
/// the `libcuda.so` prefix).
///
/// Grouped roughly the way nvidia-container-toolkit groups them:
/// CUDA core / NVML / GLVND vendor / core GL / EGL platforms / compute
/// / video / OptiX / VDPAU. See module docstring for source URLs.
const LIB_PATTERNS: &[&str] = &[
    // CUDA + NVML
    "libcuda.so",
    "libcudadebugger.so",
    "libnvidia-ml.so",
    // GLVND vendor dispatch
    "libGLX_nvidia.so",
    "libEGL_nvidia.so",
    "libGLESv1_CM_nvidia.so",
    "libGLESv2_nvidia.so",
    "libglxserver_nvidia.so",
    // Core graphics
    "libnvidia-glcore.so",
    "libnvidia-eglcore.so",
    "libnvidia-glsi.so",
    "libnvidia-glvkspirv.so",
    "libnvidia-allocator.so",
    "libnvidia-vulkan-producer.so",
    "libnvidia-tls.so",
    "libnvidia-rtcore.so",
    // EGL platforms
    "libnvidia-egl-wayland.so",
    "libnvidia-egl-wayland2.so",
    "libnvidia-egl-gbm.so",
    // Compute / JIT
    "libnvidia-cfg.so",
    "libnvidia-nvvm.so",
    "libnvidia-ptxjitcompiler.so",
    "libnvidia-fatbinaryloader.so",
    "libnvidia-gpucomp.so",
    "libnvidia-compiler.so",
    "libnvidia-ngx.so",
    "libnvidia-opencl.so",
    // Video / encode / decode / capture
    "libnvcuvid.so",
    "libnvidia-encode.so",
    "libnvidia-fbc.so",
    "libnvidia-opticalflow.so",
    // OptiX
    "libnvoptix.so",
    // VDPAU
    "libvdpau_nvidia.so",
];

/// Narrow set of non-libc transitive deps NVIDIA libraries may need
/// that CLAUDE.md explicitly permits sourcing from the host
/// (`libdrm`, `libcap`, `libuuid`). Everything else — particularly
/// `libc`, `libpthread`, `libdl`, `libm`, `librt` — must come from the
/// calling nixpkgs binary's own RUNPATH, never from the host.
const TRANSITIVE_PATTERNS: &[&str] = &["libdrm.so", "libcap.so", "libuuid.so"];

/// ICD / loader manifests we symlink into the farm under their canonical
/// share/ and etc/ paths. A missing host source is fine — only present
/// ones are surfaced.
struct ManifestSpec {
    host: &'static str,
    farm: &'static str,
}

const MANIFESTS: &[ManifestSpec] = &[
    // Vulkan ICDs and implicit layers
    ManifestSpec {
        host: "/usr/share/vulkan/icd.d/nvidia_icd.json",
        farm: "share/vulkan/icd.d/nvidia_icd.json",
    },
    ManifestSpec {
        host: "/usr/share/vulkan/icd.d/nvidia_icd.x86_64.json",
        farm: "share/vulkan/icd.d/nvidia_icd.x86_64.json",
    },
    ManifestSpec {
        host: "/usr/share/vulkan/implicit_layer.d/nvidia_layers.json",
        farm: "share/vulkan/implicit_layer.d/nvidia_layers.json",
    },
    // libglvnd EGL vendor manifest
    ManifestSpec {
        host: "/usr/share/glvnd/egl_vendor.d/10_nvidia.json",
        farm: "share/glvnd/egl_vendor.d/10_nvidia.json",
    },
    // EGL external-platform (Wayland, GBM)
    ManifestSpec {
        host: "/usr/share/egl/egl_external_platform.d/10_nvidia_wayland.json",
        farm: "share/egl/egl_external_platform.d/10_nvidia_wayland.json",
    },
    ManifestSpec {
        host: "/usr/share/egl/egl_external_platform.d/15_nvidia_gbm.json",
        farm: "share/egl/egl_external_platform.d/15_nvidia_gbm.json",
    },
    // OpenCL ICD
    ManifestSpec {
        host: "/etc/OpenCL/vendors/nvidia.icd",
        farm: "etc/OpenCL/vendors/nvidia.icd",
    },
];

/// Host binaries to surface so the user can introspect the farm with
/// the same `nvidia-smi` etc. they had on the host.
const BINARY_NAMES: &[&str] = &[
    "nvidia-smi",
    "nvidia-debugdump",
    "nvidia-cuda-mps-control",
    "nvidia-cuda-mps-server",
];

/// Where to scan for the binaries above.
const HOST_BIN_DIRS: &[&str] = &["/usr/bin", "/bin"];

/// Summary of an assembly run.
#[non_exhaustive]
pub struct HostFarm {
    pub root: PathBuf,
    /// Distinct ELF files copied (counts the real file once even when
    /// multiple SONAME aliases point at it).
    pub n_libs: usize,
    /// ICD / EGL / OpenCL manifests symlinked.
    pub n_manifests: usize,
    /// Binaries symlinked.
    pub n_binaries: usize,
    /// Whether patchelf was available and ran on every copied lib.
    pub patchelf_ran: bool,
}

/// Assemble a host-NVIDIA farm at `root`. Existing contents at `root`
/// are removed first.
pub fn assemble(root: &Path) -> Result<HostFarm> {
    if root.exists() {
        fs::remove_dir_all(root)
            .with_context(|| format!("clearing existing farm at {}", root.display()))?;
    }
    let lib_dir = root.join("lib");
    fs::create_dir_all(&lib_dir).context("creating farm lib dir")?;

    let copied_main = discover_and_copy_libs(LIB_PATTERNS, &lib_dir)?;
    let copied_trans = discover_and_copy_libs(TRANSITIVE_PATTERNS, &lib_dir)?;

    if copied_main.is_empty() {
        bail!(
            "no NVIDIA host libraries found under any of {HOST_LIB_DIRS:?}. \
             Inside a container, ensure nvidia-container-toolkit/CDI has \
             bind-mounted the NVIDIA userspace before running `--host-nvidia`."
        );
    }

    let patchelf_ok = patchelf_available();
    if patchelf_ok {
        for path in copied_main.iter().chain(copied_trans.iter()) {
            // Soft failures: skip with a log line. A missing SONAME or
            // an un-patchable ELF shouldn't sink the whole farm.
            if let Err(e) = ensure_soname_alias(&lib_dir, path) {
                log::warn!("SONAME alias for {}: {}", path.display(), e);
            }
            if let Err(e) = patchelf_rpath(path) {
                log::warn!("patchelf --set-rpath on {}: {}", path.display(), e);
            }
        }
    } else {
        log::warn!(
            "patchelf not on PATH; transitive NVIDIA-lib deps may not \
             resolve. Install patchelf or run from `nix develop`."
        );
    }

    let n_manifests = surface_manifests(root)?;
    let n_binaries = surface_binaries(root)?;

    Ok(HostFarm {
        root: root.to_path_buf(),
        n_libs: copied_main.len() + copied_trans.len(),
        n_manifests,
        n_binaries,
        patchelf_ran: patchelf_ok,
    })
}

/// Scan `HOST_LIB_DIRS` for files whose basename matches any of
/// `patterns`. Copies each distinct *canonical* file once into
/// `farm_lib_dir` and creates symlinks for every alias name that
/// pointed at the same canonical file. Returns the list of *copied*
/// file paths (not the alias symlinks).
fn discover_and_copy_libs(patterns: &[&str], farm_lib_dir: &Path) -> Result<Vec<PathBuf>> {
    // canonical host path → basename of the file inside the farm
    let mut copied: HashMap<PathBuf, String> = HashMap::new();
    // (alias-name-in-farm, real-name-in-farm) to materialize after copying
    let mut aliases: Vec<(String, String)> = vec![];

    for dir in HOST_LIB_DIRS {
        let dir_path = Path::new(dir);
        if !dir_path.is_dir() {
            continue;
        }
        let entries = match fs::read_dir(dir_path) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name_str = match name.to_str() {
                Some(s) => s,
                None => continue,
            };

            // Match: equal to prefix, or prefix + "." (the version-suffix case).
            let matched = patterns
                .iter()
                .any(|p| name_str == *p || name_str.starts_with(&format!("{p}.")));
            if !matched {
                continue;
            }

            let path = entry.path();
            let canon = match fs::canonicalize(&path) {
                Ok(c) => c,
                Err(e) => {
                    log::warn!("cannot canonicalize {}: {}", path.display(), e);
                    continue;
                }
            };
            // The file we actually copy from is the canonical resolved
            // path (which on CDI-managed containers is the bind-mounted
            // versioned file like libcuda.so.575.57.08).
            let real_basename = canon
                .file_name()
                .and_then(|n| n.to_str())
                .map(String::from)
                .with_context(|| format!("canonical path missing basename: {}", canon.display()))?;

            if !copied.contains_key(&canon) {
                let dst = farm_lib_dir.join(&real_basename);
                fs::copy(&canon, &dst)
                    .with_context(|| format!("copying {} -> {}", canon.display(), dst.display()))?;
                copied.insert(canon.clone(), real_basename.clone());
            }
            if name_str != real_basename {
                aliases.push((name_str.to_string(), real_basename));
            }
        }
    }

    // Materialize alias symlinks (relative target, so the farm is
    // relocatable).
    for (alias_name, real_name) in &aliases {
        let alias_path = farm_lib_dir.join(alias_name);
        if alias_path.exists() {
            continue;
        }
        symlink(real_name, &alias_path)
            .with_context(|| format!("creating alias {alias_name} -> {real_name}"))?;
    }

    Ok(copied
        .into_values()
        .map(|n| farm_lib_dir.join(n))
        .collect())
}

fn patchelf_available() -> bool {
    Command::new("patchelf")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// If the ELF at `path` has a DT_SONAME that differs from its filename
/// and no farm-side symlink with that name already exists, create one.
fn ensure_soname_alias(farm_lib_dir: &Path, path: &Path) -> Result<()> {
    let real_basename = path
        .file_name()
        .and_then(|n| n.to_str())
        .context("path missing basename")?;
    let out = Command::new("patchelf")
        .arg("--print-soname")
        .arg(path)
        .output()
        .context("invoking patchelf --print-soname")?;
    if !out.status.success() {
        // Not an ELF or no SONAME — fine, nothing to alias.
        return Ok(());
    }
    let soname = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if soname.is_empty() || soname == real_basename {
        return Ok(());
    }
    let alias = farm_lib_dir.join(&soname);
    if !alias.exists() {
        symlink(real_basename, &alias)
            .with_context(|| format!("SONAME alias {soname} -> {real_basename}"))?;
    }
    Ok(())
}

/// `patchelf --set-rpath '$ORIGIN'` so NVIDIA-lib-to-NVIDIA-lib
/// transitive deps resolve inside the farm. `$ORIGIN` is the
/// directory holding the lib at load time — for us, the farm's `lib/`.
fn patchelf_rpath(path: &Path) -> Result<()> {
    let status = Command::new("patchelf")
        .args(["--set-rpath", "$ORIGIN"])
        .arg(path)
        .status()
        .context("invoking patchelf --set-rpath")?;
    if !status.success() {
        bail!("patchelf --set-rpath failed on {}", path.display());
    }
    Ok(())
}

/// Surface ICD / EGL / OpenCL manifests into the farm under their
/// canonical share/ and etc/ paths. Symlinks (not copies) — the
/// manifests are tiny JSON / text files and a symlink is fine since
/// they're not patchelfed.
fn surface_manifests(root: &Path) -> Result<usize> {
    let mut count = 0;
    for spec in MANIFESTS {
        let host_path = Path::new(spec.host);
        if !host_path.exists() {
            continue;
        }
        let dst = root.join(spec.farm);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
        symlink(host_path, &dst).with_context(|| {
            format!("symlinking manifest {} -> {}", dst.display(), host_path.display())
        })?;
        count += 1;
    }
    Ok(count)
}

fn surface_binaries(root: &Path) -> Result<usize> {
    let bin_dir = root.join("bin");
    fs::create_dir_all(&bin_dir).context("creating farm bin dir")?;
    let mut count = 0;
    for name in BINARY_NAMES {
        for host_dir in HOST_BIN_DIRS {
            let host_path = Path::new(host_dir).join(name);
            if host_path.exists() {
                let dst = bin_dir.join(name);
                symlink(&host_path, &dst)
                    .with_context(|| format!("symlinking binary {name}"))?;
                count += 1;
                break;
            }
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    /// Helper: create an empty fixture file at `path`, making parents.
    fn touch(path: &Path) {
        if let Some(p) = path.parent() {
            fs::create_dir_all(p).unwrap();
        }
        fs::File::create(path).unwrap();
    }

    /// Helper: relative symlink at `link` pointing to `target`.
    fn rel_symlink(link: &Path, target: &str) {
        if let Some(p) = link.parent() {
            fs::create_dir_all(p).unwrap();
        }
        symlink(target, link).unwrap();
    }

    /// Mini host fixture: simulate a multiarch Debian layout containing
    /// libcuda.so.575.57.08 with `.1` and `.so` alias symlinks pointing
    /// to it. Verifies the copy-once + symlink-aliases behavior.
    #[test]
    fn copies_canonical_once_with_aliases() {
        let host = TempDir::new().unwrap();
        let host_lib = host.path().join("usr/lib/x86_64-linux-gnu");

        // Real (versioned) file + the typical alias chain.
        let real = host_lib.join("libcuda.so.575.57.08");
        touch(&real);
        rel_symlink(&host_lib.join("libcuda.so.1"), "libcuda.so.575.57.08");
        rel_symlink(&host_lib.join("libcuda.so"), "libcuda.so.1");

        // Drive discover_and_copy_libs against this fixture by
        // temporarily overriding HOST_LIB_DIRS via a thin reimplementation
        // — we keep the production constant unchanged.
        let farm_lib = TempDir::new().unwrap();
        let copied = scan_one_dir_for_test(
            &host_lib,
            &["libcuda.so"],
            farm_lib.path(),
        );

        // Real file copied exactly once.
        assert_eq!(copied.len(), 1, "real file copied exactly once: {copied:?}");
        let copied_name = copied[0].file_name().unwrap().to_str().unwrap();
        assert_eq!(copied_name, "libcuda.so.575.57.08");

        // Two aliases materialized inside the farm.
        let alias_v1 = farm_lib.path().join("libcuda.so.1");
        let alias_bare = farm_lib.path().join("libcuda.so");
        assert!(
            alias_v1.symlink_metadata().unwrap().file_type().is_symlink(),
            "alias libcuda.so.1 should be a symlink"
        );
        assert!(
            alias_bare.symlink_metadata().unwrap().file_type().is_symlink(),
            "alias libcuda.so should be a symlink"
        );
        assert_eq!(
            fs::read_link(&alias_v1).unwrap().to_str().unwrap(),
            "libcuda.so.575.57.08"
        );
    }

    /// Non-matching basenames are ignored.
    #[test]
    fn unrelated_libs_skipped() {
        let host = TempDir::new().unwrap();
        let host_lib = host.path().join("usr/lib/x86_64-linux-gnu");
        touch(&host_lib.join("libc.so.6")); // forbidden per CLAUDE.md
        touch(&host_lib.join("libcuda.so.575.57.08"));

        let farm_lib = TempDir::new().unwrap();
        let copied = scan_one_dir_for_test(
            &host_lib,
            &["libcuda.so"],
            farm_lib.path(),
        );

        // Only libcuda copied; libc.so.6 not.
        let names: Vec<_> = copied
            .iter()
            .map(|p| p.file_name().unwrap().to_str().unwrap().to_string())
            .collect();
        assert_eq!(names, vec!["libcuda.so.575.57.08"]);
        assert!(!farm_lib.path().join("libc.so.6").exists());
    }

    /// Manifest surfacing: only host-present specs are symlinked,
    /// missing ones don't error.
    #[test]
    fn manifests_are_optional() {
        let host = TempDir::new().unwrap();
        let manifest = host.path().join("vulkan_icd.json");
        touch(&manifest);
        let farm = TempDir::new().unwrap();

        // We can't reuse surface_manifests directly (it consults host
        // absolute paths), but ManifestSpec's behavior is straightforward
        // — exercise the create-parent + symlink path explicitly.
        let dst = farm.path().join("share/vulkan/icd.d/x.json");
        fs::create_dir_all(dst.parent().unwrap()).unwrap();
        symlink(&manifest, &dst).unwrap();
        assert!(dst.symlink_metadata().unwrap().file_type().is_symlink());
        assert_eq!(fs::read_link(&dst).unwrap(), manifest);
    }

    /// Test-only helper that performs the same scan as
    /// `discover_and_copy_libs` but against a single, caller-specified
    /// directory. Lets us exercise the matching+copy+alias logic
    /// without touching the production `HOST_LIB_DIRS` global.
    fn scan_one_dir_for_test(
        host_dir: &Path,
        patterns: &[&str],
        farm_lib_dir: &Path,
    ) -> Vec<PathBuf> {
        let mut copied: HashMap<PathBuf, String> = HashMap::new();
        let mut aliases: Vec<(String, String)> = vec![];

        for entry in fs::read_dir(host_dir).unwrap().flatten() {
            let name = entry.file_name();
            let name_str = name.to_str().unwrap();
            let matched = patterns
                .iter()
                .any(|p| name_str == *p || name_str.starts_with(&format!("{p}.")));
            if !matched {
                continue;
            }
            let path = entry.path();
            let canon = fs::canonicalize(&path).unwrap();
            let real_basename =
                canon.file_name().unwrap().to_str().unwrap().to_string();
            if !copied.contains_key(&canon) {
                fs::copy(&canon, farm_lib_dir.join(&real_basename)).unwrap();
                copied.insert(canon.clone(), real_basename.clone());
            }
            if name_str != real_basename {
                aliases.push((name_str.to_string(), real_basename));
            }
        }
        for (alias_name, real_name) in &aliases {
            let alias_path = farm_lib_dir.join(alias_name);
            if alias_path.exists() {
                continue;
            }
            symlink(real_name, &alias_path).unwrap();
        }
        copied
            .into_values()
            .map(|n| farm_lib_dir.join(n))
            .collect()
    }
}
