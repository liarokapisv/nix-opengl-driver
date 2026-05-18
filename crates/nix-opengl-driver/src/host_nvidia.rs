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
const DEFAULT_LIB_DIRS: &[&str] = &[
    "/usr/lib/x86_64-linux-gnu", // Debian / Ubuntu multiarch
    "/usr/lib64",                // Fedora / RHEL / openSUSE
    "/lib/x86_64-linux-gnu",
    "/lib64",
    "/usr/lib", // Arch and minimal layouts
];

/// Search roots for ICD/loader manifests. Tested in order; the first
/// hit wins. Each `ManifestSpec.host` path is resolved relative to one
/// of these roots — so when verifying against a `.deb` extraction we
/// can point the search at the extraction root and still discover
/// `usr/share/vulkan/icd.d/nvidia_icd.x86_64.json` etc.
const DEFAULT_FS_ROOTS: &[&str] = &["/"];

/// Where on the filesystem to look for NVIDIA artifacts. Production
/// callers use `HostScan::default()` (the well-known multiarch layout);
/// tests and the `verify-host-nvidia` subcommand point this at an
/// arbitrary root (e.g. the directory produced by `dpkg-deb -x`
/// against Ubuntu's `libnvidia-*.deb` family).
#[non_exhaustive]
#[derive(Debug, Clone)]
pub struct HostScan {
    pub lib_dirs: Vec<PathBuf>,
    pub fs_roots: Vec<PathBuf>,
}

impl Default for HostScan {
    fn default() -> Self {
        Self {
            lib_dirs: DEFAULT_LIB_DIRS.iter().map(PathBuf::from).collect(),
            fs_roots: DEFAULT_FS_ROOTS.iter().map(PathBuf::from).collect(),
        }
    }
}

impl HostScan {
    /// Rebase a default scan onto a single root prefix. Useful for
    /// pointing the scanner at a `.deb`-extraction tmpdir whose layout
    /// mirrors a Debian/Ubuntu install (`./usr/lib/x86_64-linux-gnu`,
    /// `./usr/share/...`, etc.).
    pub fn rebased_under(root: &Path) -> Self {
        let prefix = |p: &str| -> PathBuf {
            // Trim leading "/" so .join works.
            root.join(p.trim_start_matches('/'))
        };
        Self {
            lib_dirs: DEFAULT_LIB_DIRS.iter().map(|p| prefix(p)).collect(),
            fs_roots: vec![root.to_path_buf()],
        }
    }
}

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
    "libnvidia-egl-xcb.so",  // EGL+XCB shim, ships with 575+
    "libnvidia-egl-xlib.so", // EGL+Xlib shim, ships with 575+
    // Compute / JIT
    "libnvidia-cfg.so",
    "libnvidia-nvvm.so",
    "libnvidia-nvvm70.so", // ABI-bumped NVVM, ships alongside libnvidia-nvvm.so on 580+
    "libnvidia-ptxjitcompiler.so",
    "libnvidia-fatbinaryloader.so",
    "libnvidia-gpucomp.so",
    "libnvidia-compiler.so",
    "libnvidia-ngx.so",
    "libnvidia-opencl.so",
    // PKCS#11 + crypto. builder.sh deletes the OpenSSL-1.1 variant
    // (`libnvidia-pkcs11.so*` glob) but NOT the OpenSSL-3 variant —
    // confirmed by the build-time-vs-.run comparison. So include the
    // openssl3 flavor in LIB_PATTERNS; the older one stays in
    // DENYLIST.
    "libnvidia-pkcs11-openssl3.so",
    // Video / encode / decode / capture
    "libnvcuvid.so",
    "libnvidia-encode.so",
    "libnvidia-fbc.so",
    "libnvidia-opticalflow.so",
    // OptiX
    "libnvoptix.so",
    // VDPAU
    "libvdpau_nvidia.so",
    // Driver API surface, present/vsync, Vulkan SC — all introduced in
    // recent driver releases (570/575/580).
    "libnvidia-api.so",
    "libnvidia-present.so",
    "libnvidia-vksc-core.so",
    // Sandbox utilities (GSP-firmware process isolation) + tile-based
    // rasterization helper. Both introduced in driver 595.
    "libnvidia-sandboxutils.so",
    "libnvidia-tileiras.so",
    // (libnvidia-wayland-client* is a legacy lib — see DENYLIST.)
];

/// NVIDIA-prefixed libraries we deliberately do NOT include in the
/// farm. These match `looks_nvidia_related` (because they're literally
/// named `libnvidia-...`) but the verify subcommand should NOT flag
/// them as coverage gaps. The build-time NVIDIA farm
/// (`nvidiaPackages.mkDriver`) doesn't include them either: nixpkgs's
/// `pkgs/os-specific/linux/nvidia-x11/builder.sh` explicitly `rm -f`s
/// each of these during the install phase, with a comment explaining
/// why.
///
/// Each entry is a filename prefix (same matching rule as `LIB_PATTERNS`).
const DENYLIST: &[&str] = &[
    // GTK widget glue for the nvidia-settings GUI. builder.sh comment:
    // "built from source". UI helper, not render path.
    "libnvidia-gtk2.so",
    "libnvidia-gtk3.so",
    // Legacy Wayland-client wire-protocol helper. nixpkgs deletes it
    // in builder.sh with the comment "built from source" — empirically
    // misleading: no nixpkgs derivation rebuilds it, because no binary
    // needs it. On a current Ubuntu 580 install the file isn't even
    // present, and `libnvidia-egl-wayland.so` (binary or from-source
    // via `pkgs.egl-wayland`) links only against the standard
    // `libwayland-{client,server}.so.0`. Looks like an intermediate-
    // driver-version artifact that NVIDIA dropped. Denylist for the
    // verify path in case some older driver still has it around.
    "libnvidia-wayland-client.so",
    // PKCS#11 driver-signature helper. builder.sh's glob
    // `libnvidia-pkcs11.so*` matches only the OpenSSL-1.1-linked
    // variant — NOT the `-openssl3` variant which has a different
    // basename. The build-time-vs-.run comparison confirmed this:
    // libnvidia-pkcs11-openssl3.so.<VER> is in BOTH the nixpkgs farm
    // and NVIDIA's release. So we deny only the narrower one.
    "libnvidia-pkcs11.so",
    // GLX server-side library and frame-buffer write-back. builder.sh
    // comment: "handled separately" — these are Xorg-server modules,
    // not client-loaded libs. Live in /usr/lib/xorg/modules/ on the
    // host, not in /run/opengl-driver/.
    "libglx.so",
    "libnvidia-wfb.so",
];

fn is_denylisted(name: &str) -> bool {
    DENYLIST
        .iter()
        .any(|p| name == *p || name.starts_with(&format!("{p}.")))
}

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

// Note: we deliberately do NOT surface binaries (nvidia-smi,
// nvidia-debugdump, nvidia-cuda-mps-*) into the farm. The nixpkgs
// build-time reference (`mkDriver libsOnly=true`) doesn't ship them
// either — they're userland tools, not render/compute libraries.
// /run/opengl-driver on NixOS is libs-only; users get nvidia-smi from
// the host's /usr/bin (apt-installed) or via
// `nix shell nixpkgs#linuxPackages.nvidia_x11 -c nvidia-smi`.

/// Summary of an assembly run.
#[non_exhaustive]
pub struct HostFarm {
    pub root: PathBuf,
    /// Distinct ELF files copied (counts the real file once even when
    /// multiple SONAME aliases point at it).
    pub n_libs: usize,
    /// ICD / EGL / OpenCL manifests symlinked.
    pub n_manifests: usize,
    /// Whether patchelf was available and ran on every copied lib.
    pub patchelf_ran: bool,
}

/// Assemble a host-NVIDIA farm at `root`, scanning the standard host
/// paths (`/usr/lib*`, `/usr/share/...`, `/usr/bin`). Existing contents
/// at `root` are removed first.
pub fn assemble(root: &Path) -> Result<HostFarm> {
    assemble_with(root, &HostScan::default())
}

/// Assemble a host-NVIDIA farm at `root`, scanning the directories
/// specified in `scan`. Used both by `assemble` (production) and by
/// `verify-host-nvidia` (which rebases the scan onto a `.deb`-extraction
/// tmpdir).
pub fn assemble_with(root: &Path, scan: &HostScan) -> Result<HostFarm> {
    if root.exists() {
        fs::remove_dir_all(root)
            .with_context(|| format!("clearing existing farm at {}", root.display()))?;
    }
    let lib_dir = root.join("lib");
    fs::create_dir_all(&lib_dir).context("creating farm lib dir")?;

    let copied_main = discover_and_copy_libs(&scan.lib_dirs, LIB_PATTERNS, &lib_dir)?;
    let copied_trans = discover_and_copy_libs(&scan.lib_dirs, TRANSITIVE_PATTERNS, &lib_dir)?;

    if copied_main.is_empty() {
        bail!(
            "no NVIDIA host libraries found under any of {:?}. \
             Inside a container, ensure nvidia-container-toolkit/CDI has \
             bind-mounted the NVIDIA userspace before running `--host-nvidia`.",
            scan.lib_dirs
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

    let n_manifests = surface_manifests(root, &scan.fs_roots)?;

    Ok(HostFarm {
        root: root.to_path_buf(),
        n_libs: copied_main.len() + copied_trans.len(),
        n_manifests,
        patchelf_ran: patchelf_ok,
    })
}

/// Scan `lib_dirs` for files whose basename matches any of `patterns`.
/// Copies each distinct *canonical* file once into `farm_lib_dir` and
/// creates symlinks for every alias name that pointed at the same
/// canonical file. Returns the list of *copied* file paths (not the
/// alias symlinks).
fn discover_and_copy_libs(
    lib_dirs: &[PathBuf],
    patterns: &[&str],
    farm_lib_dir: &Path,
) -> Result<Vec<PathBuf>> {
    // canonical host path → basename of the file inside the farm
    let mut copied: HashMap<PathBuf, String> = HashMap::new();
    // (alias-name-in-farm, real-name-in-farm) to materialize after copying
    let mut aliases: Vec<(String, String)> = vec![];

    for dir_path in lib_dirs {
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

    Ok(copied.into_values().map(|n| farm_lib_dir.join(n)).collect())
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
///
/// `fs_roots` is the list of filesystem prefixes to try for each
/// `ManifestSpec.host`. In production this is `["/"]`; under `verify-
/// host-nvidia` it's a `.deb`-extraction tmpdir so we look up
/// `/usr/share/vulkan/icd.d/nvidia_icd.json` under `<root>/usr/share/...`.
fn surface_manifests(root: &Path, fs_roots: &[PathBuf]) -> Result<usize> {
    let mut count = 0;
    for spec in MANIFESTS {
        let relative = spec.host.trim_start_matches('/');
        let host_path = fs_roots
            .iter()
            .map(|r| r.join(relative))
            .find(|p| p.exists());
        let host_path = match host_path {
            Some(p) => p,
            None => continue,
        };
        let dst = root.join(spec.farm);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
        }
        symlink(&host_path, &dst).with_context(|| {
            format!(
                "symlinking manifest {} -> {}",
                dst.display(),
                host_path.display()
            )
        })?;
        count += 1;
    }
    Ok(count)
}

/// Walk a directory and collect canonical SONAMEs for every ELF
/// `.so` file in it. Symlink aliases inside the directory collapse to
/// their canonical SONAME, so e.g. `libcuda.so` + `libcuda.so.1` +
/// `libcuda.so.575.64.05` (where each is a symlink chain ending at one
/// real file) all dedupe to `libcuda.so.1`.
///
/// Files with no DT_SONAME or that aren't ELFs are skipped. The
/// resulting set is the "what NVIDIA libs are in this tree" identifier
/// space, suitable for diffing between two trees (e.g. a nixpkgs-built
/// `nvidia_x11.out` farm vs a raw `.run`-extracted directory).
///
/// Walks one level of subdirectories too, because nixpkgs's
/// `nvidia-x11/builder.sh` moves VDPAU drivers into a `vdpau/`
/// subdirectory of the lib output.
pub fn enumerate_lib_sonames(dir: &Path) -> Result<std::collections::BTreeSet<String>> {
    use std::collections::BTreeSet;
    let mut sonames: BTreeSet<String> = BTreeSet::new();
    collect_sonames_in(dir, &mut sonames);
    // One level of subdirs (for nixpkgs's vdpau/ subdir).
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                collect_sonames_in(&entry.path(), &mut sonames);
            }
        }
    }
    Ok(sonames)
}

fn collect_sonames_in(dir: &Path, out: &mut std::collections::BTreeSet<String>) {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let canon = match fs::canonicalize(&path) {
            Ok(c) => c,
            Err(_) => continue,
        };
        let basename = canon.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !basename.contains(".so") {
            continue;
        }
        let pe = std::process::Command::new("patchelf")
            .arg("--print-soname")
            .arg(&canon)
            .output();
        let pe = match pe {
            Ok(o) if o.status.success() => o,
            _ => continue,
        };
        let soname = String::from_utf8_lossy(&pe.stdout).trim().to_string();
        if !soname.is_empty() {
            out.insert(soname);
        }
    }
}

/// Filter `sonames` down to just the ones that look NVIDIA-related.
/// Drops nixpkgs's `buildEnv`-added loader/dispatcher libs (libvulkan,
/// libva*, libvdpau, libigfxcmrt, etc.) that aren't part of NVIDIA's
/// official release — we don't want them muddying the build-time-vs-
/// .run-installer comparison.
fn filter_to_nvidia_sonames<I>(sonames: I) -> std::collections::BTreeSet<String>
where
    I: IntoIterator<Item = String>,
{
    sonames
        .into_iter()
        .filter(|s| looks_nvidia_related(s))
        .collect()
}

/// Result of a `verify-build-time-nvidia` comparison: the nixpkgs
/// build-time farm's lib set vs. the canonical `.run`-installer set
/// at the same driver version.
#[non_exhaustive]
#[derive(Debug, Default)]
pub struct BuildTimeReport {
    pub version: String,
    /// SONAMEs in the nixpkgs `nvidia_x11.out` farm.
    pub nixpkgs_libs: Vec<String>,
    /// SONAMEs in the `.run`-installer extraction (the canonical set
    /// NVIDIA itself ships).
    pub run_libs: Vec<String>,
    /// SONAMEs in BOTH trees — i.e., libs nixpkgs correctly carries
    /// forward from NVIDIA's release.
    pub common: Vec<String>,
    /// SONAMEs in `.run` but NOT in the nixpkgs farm AND that match a
    /// DENYLIST entry — expected, this is the set nixpkgs's
    /// `builder.sh` deliberately deletes.
    pub run_only_expected: Vec<String>,
    /// SONAMEs in `.run` but NOT in the nixpkgs farm AND that DON'T
    /// match DENYLIST — a regression signal. Means either a new lib
    /// nixpkgs's mkDriver dropped silently, or our DENYLIST is missing
    /// an entry.
    pub run_only_unexpected: Vec<String>,
    /// SONAMEs in the nixpkgs farm but NOT in `.run` — should always
    /// be empty; if non-empty, nixpkgs is somehow synthesising libs
    /// that aren't in NVIDIA's release.
    pub nixpkgs_only: Vec<String>,
}

impl BuildTimeReport {
    pub fn is_clean(&self) -> bool {
        self.run_only_unexpected.is_empty() && self.nixpkgs_only.is_empty()
    }
}

/// Match a SONAME against our LIB_PATTERNS/DENYLIST naming style.
/// Both `LIB_PATTERNS` entries (like `libcuda.so`) and SONAMEs (like
/// `libcuda.so.1`) follow the same `<basename>.so[.<version>]`
/// convention, so prefix matching is enough.
fn soname_matches_prefix_list(soname: &str, prefixes: &[&str]) -> bool {
    prefixes
        .iter()
        .any(|p| soname == *p || soname.starts_with(&format!("{p}.")))
}

/// Compare the nixpkgs build-time NVIDIA farm against the canonical
/// `.run`-installer set for the same driver version.
///
/// - `nixpkgs_farm_lib_dir`: path to `<nixpkgs-farm>/lib/`, typically
///   produced by `build::build_farm(&Driver::Nvidia(version), …)`.
/// - `run_extract_dir`: directory holding the raw output of
///   `sh NVIDIA-Linux-x86_64-<VER>.run --extract-only --target <DIR>`.
///   Top-level `.so.*` files are the canonical NVIDIA libraries
///   before any distro repackaging.
pub fn verify_build_time(
    version: &str,
    nixpkgs_farm_lib_dir: &Path,
    run_extract_dir: &Path,
) -> Result<BuildTimeReport> {
    // Our nixpkgs farm template includes loader/dispatcher packages
    // (vulkan-loader, libva, libvdpau, intel-media-driver, etc.) in
    // its buildEnv. Those aren't part of NVIDIA's .run release and
    // shouldn't muddy this comparison. Filter both sides down to
    // NVIDIA-looking SONAMEs only — the test is "does nixpkgs's
    // NVIDIA shipping match NVIDIA's NVIDIA shipping", not "is the
    // farm a superset of NVIDIA's release".
    let nixpkgs_set = filter_to_nvidia_sonames(enumerate_lib_sonames(nixpkgs_farm_lib_dir)?);
    let run_set = filter_to_nvidia_sonames(enumerate_lib_sonames(run_extract_dir)?);

    let common: Vec<String> = nixpkgs_set.intersection(&run_set).cloned().collect();
    let mut nixpkgs_only: Vec<String> = nixpkgs_set.difference(&run_set).cloned().collect();
    nixpkgs_only.sort();

    let run_only: Vec<String> = run_set.difference(&nixpkgs_set).cloned().collect();
    let mut run_only_expected = Vec::new();
    let mut run_only_unexpected = Vec::new();
    for s in run_only {
        if soname_matches_prefix_list(&s, DENYLIST) {
            run_only_expected.push(s);
        } else {
            run_only_unexpected.push(s);
        }
    }
    run_only_expected.sort();
    run_only_unexpected.sort();

    Ok(BuildTimeReport {
        version: version.to_string(),
        nixpkgs_libs: nixpkgs_set.into_iter().collect(),
        run_libs: run_set.into_iter().collect(),
        common,
        run_only_expected,
        run_only_unexpected,
        nixpkgs_only,
    })
}

/// Result of a `verify-host-nvidia` comparison.
#[non_exhaustive]
#[derive(Debug, Default)]
pub struct VerifyReport {
    /// Distinct canonical NVIDIA `.so` files found under the source
    /// tree's `lib_dirs` *that matched our pattern set* (by canonical
    /// path; one entry per real ELF).
    pub source_libs: Vec<String>,
    /// Distinct canonical files materialized under `<farm>/lib/`.
    pub farm_libs: Vec<String>,
    /// Libs that were in the source AND matched our patterns but
    /// didn't make it into the farm. Non-empty here means an internal
    /// bug in `assemble_with` (e.g. a refactor dropped a file).
    pub missing_in_farm: Vec<String>,
    /// Libs that look NVIDIA-related by basename heuristic
    /// (`libnvidia-*`, `libcuda*`, `libGLX_nvidia*`, `libEGL_nvidia*`,
    /// `libnvcuvid*`, `libnvoptix*`, `libvdpau_nvidia*`) but did NOT
    /// match `LIB_PATTERNS`. Non-empty here means the pattern set has
    /// a gap — a new NVIDIA lib that we need to add to `LIB_PATTERNS`.
    pub uncovered_nvidia_libs: Vec<String>,
    /// Manifests surfaced (relative to farm root).
    pub manifests: Vec<String>,
}

impl VerifyReport {
    pub fn is_clean(&self) -> bool {
        self.missing_in_farm.is_empty() && self.uncovered_nvidia_libs.is_empty()
    }
}

/// Heuristic: does this basename "look NVIDIA-related" by name alone,
/// independent of `LIB_PATTERNS`? Used by the verify path to detect
/// new NVIDIA libraries that have shown up in a newer .deb release
/// but aren't yet in our pattern allowlist.
fn looks_nvidia_related(name: &str) -> bool {
    name.starts_with("libnvidia-")
        || name.starts_with("libnvidia.")
        || name.starts_with("libcuda.")
        || name == "libcuda.so"
        || name.starts_with("libcudadebugger.")
        || name == "libcudadebugger.so"
        || name.starts_with("libGLX_nvidia.")
        || name == "libGLX_nvidia.so"
        || name.starts_with("libEGL_nvidia.")
        || name == "libEGL_nvidia.so"
        || name.starts_with("libGLESv1_CM_nvidia.")
        || name == "libGLESv1_CM_nvidia.so"
        || name.starts_with("libGLESv2_nvidia.")
        || name == "libGLESv2_nvidia.so"
        || name.starts_with("libglxserver_nvidia.")
        || name == "libglxserver_nvidia.so"
        || name.starts_with("libnvcuvid.")
        || name == "libnvcuvid.so"
        || name.starts_with("libnvoptix.")
        || name == "libnvoptix.so"
        // Catch-all for the `libnv*` family that isn't already covered
        // above — driver releases occasionally introduce new libs in
        // this namespace (e.g. libnvvm70.so on 580). The verify
        // subcommand will still flag them as uncovered if they aren't
        // in LIB_PATTERNS.
        || name.starts_with("libnv")
        || name.starts_with("libvdpau_nvidia.")
        || name == "libvdpau_nvidia.so"
}

fn matches_lib_patterns(name: &str) -> bool {
    LIB_PATTERNS
        .iter()
        .any(|p| name == *p || name.starts_with(&format!("{p}.")))
}

/// Run `assemble_with` against `source_root` and produce a structured
/// diff against the source tree. Caller decides what to do on a
/// non-empty `missing_in_farm` (typically: print and exit non-zero).
///
/// `source_root` is typically a directory produced by `dpkg-deb -x` on
/// Ubuntu's `libnvidia-*.deb` / `nvidia-utils-*.deb` package set. The
/// .deb extraction layout mirrors a real root: `usr/lib/x86_64-linux-gnu`,
/// `usr/share/vulkan/icd.d`, `usr/bin`, etc.
pub fn verify_against_source(source_root: &Path, farm_root: &Path) -> Result<VerifyReport> {
    let scan = HostScan::rebased_under(source_root);
    let _farm = assemble_with(farm_root, &scan)?;

    // Enumerate canonical NVIDIA files in the source (the ground truth)
    // and in the farm (what we actually produced), then compute the diff.
    let (covered, uncovered) = enumerate_source_libs(&scan.lib_dirs);
    let farm_libs = list_real_files(&farm_root.join("lib"));

    let mut missing = Vec::new();
    for s in &covered {
        if !farm_libs.contains(s) {
            missing.push(s.clone());
        }
    }
    missing.sort();

    let mut manifests = list_relative_symlinks(farm_root, "share");
    manifests.extend(list_relative_symlinks(farm_root, "etc"));
    manifests.sort();

    Ok(VerifyReport {
        source_libs: {
            let mut v = covered;
            v.sort();
            v
        },
        farm_libs: {
            let mut v = farm_libs;
            v.sort();
            v
        },
        missing_in_farm: missing,
        uncovered_nvidia_libs: {
            let mut v = uncovered;
            v.sort();
            v
        },
        manifests,
    })
}

/// Enumerate the *real* NVIDIA library files under `lib_dirs`. Returns
/// `(covered, uncovered)`:
///   - `covered`: canonical basenames whose original name matched
///     `LIB_PATTERNS` (the libs we expect to surface).
///   - `uncovered`: canonical basenames whose name *looks* NVIDIA-
///     related (`libnvidia-*`, `libcuda*`, `libGLX_nvidia*`, …) but
///     did NOT match `LIB_PATTERNS`. These are the coverage gaps —
///     either a newly-introduced NVIDIA lib our patterns don't know
///     about, or a false-positive that should be added to a denylist.
///
/// Aliases (`libcuda.so` → `libcuda.so.1` → real) collapse to one
/// entry — the canonical real file's basename — in whichever bucket
/// the original matching name pointed at.
fn enumerate_source_libs(lib_dirs: &[PathBuf]) -> (Vec<String>, Vec<String>) {
    use std::collections::BTreeSet;
    let mut covered: BTreeSet<String> = BTreeSet::new();
    let mut uncovered: BTreeSet<String> = BTreeSet::new();

    for dir_path in lib_dirs {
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
            let canon = match fs::canonicalize(entry.path()) {
                Ok(c) => c,
                Err(_) => continue,
            };
            let canon_base = match canon.file_name().and_then(|n| n.to_str()) {
                Some(b) => b.to_string(),
                None => continue,
            };

            if matches_lib_patterns(name_str) {
                covered.insert(canon_base);
            } else if looks_nvidia_related(name_str) && !is_denylisted(name_str) {
                uncovered.insert(canon_base);
            }
        }
    }
    (
        covered.into_iter().collect(),
        uncovered.into_iter().collect(),
    )
}

fn list_real_files(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return out,
    };
    for entry in entries.flatten() {
        let meta = match entry.file_type() {
            Ok(m) => m,
            Err(_) => continue,
        };
        // We want the *real* files, not the alias symlinks.
        if meta.is_file() {
            if let Some(s) = entry.file_name().to_str() {
                out.push(s.to_string());
            }
        }
    }
    out
}

fn list_relative_symlinks(root: &Path, sub: &str) -> Vec<String> {
    fn walk(base: &Path, current: &Path, acc: &mut Vec<String>) {
        let entries = match fs::read_dir(current) {
            Ok(e) => e,
            Err(_) => return,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let meta = match entry.file_type() {
                Ok(m) => m,
                Err(_) => continue,
            };
            if meta.is_dir() {
                walk(base, &path, acc);
            } else if let Ok(rel) = path.strip_prefix(base) {
                acc.push(rel.display().to_string());
            }
        }
    }
    let mut acc = Vec::new();
    walk(root, &root.join(sub), &mut acc);
    acc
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

        let farm_lib = TempDir::new().unwrap();
        let copied =
            discover_and_copy_libs(&[host_lib.clone()], &["libcuda.so"], farm_lib.path()).unwrap();

        // Real file copied exactly once.
        assert_eq!(copied.len(), 1, "real file copied exactly once: {copied:?}");
        let copied_name = copied[0].file_name().unwrap().to_str().unwrap();
        assert_eq!(copied_name, "libcuda.so.575.57.08");

        // Two aliases materialized inside the farm.
        let alias_v1 = farm_lib.path().join("libcuda.so.1");
        let alias_bare = farm_lib.path().join("libcuda.so");
        assert!(
            alias_v1
                .symlink_metadata()
                .unwrap()
                .file_type()
                .is_symlink(),
            "alias libcuda.so.1 should be a symlink"
        );
        assert!(
            alias_bare
                .symlink_metadata()
                .unwrap()
                .file_type()
                .is_symlink(),
            "alias libcuda.so should be a symlink"
        );
        assert_eq!(
            fs::read_link(&alias_v1).unwrap().to_str().unwrap(),
            "libcuda.so.575.57.08"
        );
    }

    /// Non-matching basenames are ignored. Specifically: libc.so.6
    /// MUST NOT make it into the farm (CLAUDE.md libc-ABI rule).
    #[test]
    fn unrelated_libs_skipped() {
        let host = TempDir::new().unwrap();
        let host_lib = host.path().join("usr/lib/x86_64-linux-gnu");
        touch(&host_lib.join("libc.so.6")); // forbidden per CLAUDE.md
        touch(&host_lib.join("libcuda.so.575.57.08"));

        let farm_lib = TempDir::new().unwrap();
        let copied =
            discover_and_copy_libs(&[host_lib.clone()], LIB_PATTERNS, farm_lib.path()).unwrap();

        let names: Vec<_> = copied
            .iter()
            .map(|p| p.file_name().unwrap().to_str().unwrap().to_string())
            .collect();
        assert_eq!(names, vec!["libcuda.so.575.57.08"]);
        assert!(!farm_lib.path().join("libc.so.6").exists());
    }

    /// `surface_manifests` finds manifests via the configurable
    /// `fs_roots` list, so a `.deb`-extraction root works just like
    /// `/` in production.
    #[test]
    fn manifests_resolved_under_rebased_root() {
        let host = TempDir::new().unwrap();
        let icd_dir = host.path().join("usr/share/vulkan/icd.d");
        fs::create_dir_all(&icd_dir).unwrap();
        fs::write(
            icd_dir.join("nvidia_icd.x86_64.json"),
            r#"{"file_format_version":"1.0.0"}"#,
        )
        .unwrap();

        let farm = TempDir::new().unwrap();
        let n = surface_manifests(farm.path(), &[host.path().to_path_buf()]).unwrap();
        assert_eq!(n, 1);

        let surfaced = farm
            .path()
            .join("share/vulkan/icd.d/nvidia_icd.x86_64.json");
        assert!(surfaced
            .symlink_metadata()
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(
            fs::read_link(&surfaced).unwrap(),
            icd_dir.join("nvidia_icd.x86_64.json")
        );
    }

    /// Denylisted libs (libnvidia-gtk3 et al.) are NVIDIA-prefixed but
    /// the build-time `mkDriver libsOnly=true` farm doesn't ship them,
    /// so we intentionally don't either. Verify must NOT flag them as
    /// coverage gaps.
    #[test]
    fn denylisted_libs_not_flagged() {
        let source = TempDir::new().unwrap();
        let source_lib = source.path().join("usr/lib/x86_64-linux-gnu");
        fs::create_dir_all(&source_lib).unwrap();
        // Distro ships libnvidia-gtk3 (the nvidia-settings GUI helper).
        // It's NVIDIA-prefixed but explicitly denylisted.
        touch(&source_lib.join("libnvidia-gtk3.so.595.71.05"));
        // Control: a real render-path lib we DO cover.
        touch(&source_lib.join("libcuda.so.595.71.05"));

        let farm = TempDir::new().unwrap();
        let report = verify_against_source(source.path(), farm.path()).unwrap();

        assert!(
            report.uncovered_nvidia_libs.is_empty(),
            "denylisted lib should not appear in uncovered_nvidia_libs: {:?}",
            report.uncovered_nvidia_libs
        );
        assert!(
            report.is_clean(),
            "report with denylisted-only extras is clean"
        );
    }

    /// Verify: source contains a NVIDIA-looking lib that LIB_PATTERNS
    /// doesn't know about (e.g. a hypothetical libnvidia-pkcs11). The
    /// verify report should flag it under `uncovered_nvidia_libs`,
    /// not silently ignore it.
    #[test]
    fn uncovered_libs_flagged() {
        let source = TempDir::new().unwrap();
        let source_lib = source.path().join("usr/lib/x86_64-linux-gnu");
        fs::create_dir_all(&source_lib).unwrap();
        // Known covered lib (control).
        touch(&source_lib.join("libcuda.so.575.57.08"));
        // NVIDIA-looking but not in LIB_PATTERNS (the "future lib"
        // scenario — pick a name that's not real, so the test stays
        // green even as we backfill LIB_PATTERNS over time).
        touch(&source_lib.join("libnvidia-future-thing.so.999.0.0"));
        // Definitely not NVIDIA — should be ignored, not flagged.
        touch(&source_lib.join("libc.so.6"));

        let farm = TempDir::new().unwrap();
        let report = verify_against_source(source.path(), farm.path()).unwrap();

        assert!(
            report.source_libs.contains(&"libcuda.so.575.57.08".into()),
            "covered lib missing from source_libs: {report:?}"
        );
        assert!(
            report
                .uncovered_nvidia_libs
                .iter()
                .any(|l| l.starts_with("libnvidia-future-thing")),
            "uncovered lib not flagged: {report:?}"
        );
        // libc.so.6 must not appear in either bucket — it's not
        // NVIDIA-related at all.
        assert!(!report.source_libs.iter().any(|l| l.starts_with("libc.")));
        assert!(!report
            .uncovered_nvidia_libs
            .iter()
            .any(|l| l.starts_with("libc.")));
        assert!(
            !report.is_clean(),
            "report with uncovered libs is_clean=false"
        );
    }

    /// End-to-end assembly against a synthetic `.deb`-style root.
    /// Verifies that `HostScan::rebased_under` correctly threads the
    /// root through to lib discovery, manifest surfacing, and binary
    /// surfacing — i.e. the path the `verify-host-nvidia` subcommand
    /// will use.
    #[test]
    fn assemble_with_rebased_root_finds_everything() {
        let host = TempDir::new().unwrap();
        let lib = host.path().join("usr/lib/x86_64-linux-gnu");
        let icd = host.path().join("usr/share/vulkan/icd.d");
        for d in [&lib, &icd] {
            fs::create_dir_all(d).unwrap();
        }
        touch(&lib.join("libcuda.so.575.57.08"));
        rel_symlink(&lib.join("libcuda.so.1"), "libcuda.so.575.57.08");
        touch(&lib.join("libnvidia-ml.so.575.57.08"));
        rel_symlink(&lib.join("libnvidia-ml.so.1"), "libnvidia-ml.so.575.57.08");
        fs::write(
            icd.join("nvidia_icd.x86_64.json"),
            r#"{"file_format_version":"1.0.0"}"#,
        )
        .unwrap();
        // Even if host had nvidia-smi at /usr/bin, the farm should NOT
        // pick it up — the build-time `mkDriver libsOnly=true` farm has
        // no bin/, so neither do we.
        let bin = host.path().join("usr/bin");
        fs::create_dir_all(&bin).unwrap();
        touch(&bin.join("nvidia-smi"));

        let farm = TempDir::new().unwrap();
        let scan = HostScan::rebased_under(host.path());
        let result = assemble_with(farm.path(), &scan).unwrap();

        assert!(
            result.n_libs >= 2,
            "n_libs >= 2 ({}: {:?})",
            result.n_libs,
            scan
        );
        assert_eq!(result.n_manifests, 1);

        // Spot-check farm layout.
        assert!(farm.path().join("lib/libcuda.so.575.57.08").exists());
        assert!(farm.path().join("lib/libnvidia-ml.so.575.57.08").exists());
        assert!(farm
            .path()
            .join("share/vulkan/icd.d/nvidia_icd.x86_64.json")
            .symlink_metadata()
            .unwrap()
            .file_type()
            .is_symlink());
        // bin/ must not exist — see libsOnly comment above.
        assert!(
            !farm.path().join("bin/nvidia-smi").exists(),
            "bin/ should not be populated; nixpkgs mkDriver libsOnly=true ships no binaries"
        );
    }
}
