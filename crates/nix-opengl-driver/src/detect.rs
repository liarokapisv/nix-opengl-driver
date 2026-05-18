use anyhow::{anyhow, Context, Result};
use regex::Regex;
use std::{fs, path::Path, sync::LazyLock};

static NVIDIA_VERSION_RE: LazyLock<Regex> = LazyLock::new(|| {
    // safe: literal pattern, validated at first access; failure here is a
    // build-time bug not a runtime condition
    #[allow(clippy::expect_used)]
    Regex::new(r"Kernel Module\s+([\d\.]+)").expect("NVIDIA_VERSION_RE compiles")
});

/// Which driver stack is active
#[derive(Debug)]
#[non_exhaustive]
pub enum Driver {
    Nvidia(String),
    Mesa,
}

impl Driver {
    /// Canonical "detected" string stored in `state.json` so we can
    /// compare a fresh detection against the last-synced state.
    pub fn detected_string(&self) -> String {
        match self {
            Driver::Nvidia(v) => format!("nvidia {v}"),
            Driver::Mesa => "mesa".into(),
        }
    }
}

/// Detect NVIDIA vs Mesa
pub fn detect_driver() -> Result<Driver> {
    let npath = Path::new("/proc/driver/nvidia/version");
    if npath.exists() {
        let txt = fs::read_to_string(npath).context("reading NVIDIA version")?;
        let cap = NVIDIA_VERSION_RE
            .captures(&txt)
            .ok_or_else(|| anyhow!("failed to parse NVIDIA version"))?;
        let version = cap
            .get(1)
            .ok_or_else(|| anyhow!("NVIDIA version regex matched but capture 1 is missing"))?
            .as_str()
            .to_string();
        return Ok(Driver::Nvidia(version));
    }
    Ok(Driver::Mesa)
}
