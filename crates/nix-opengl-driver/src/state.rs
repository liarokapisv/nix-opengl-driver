use crate::detect::Driver;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

pub const GCROOT_SYMLINK: &str = "/nix/var/nix/gcroots/nix-opengl-driver/current";
pub const STATE_DIR: &str = "/var/lib/nix-opengl-driver";
pub const STATE_FILE: &str = "/var/lib/nix-opengl-driver/state.json";
pub const STATE_BAK: &str = "/var/lib/nix-opengl-driver/state.json.bak";

#[derive(Serialize, Deserialize)]
#[non_exhaustive]
pub struct State {
    pub detected: String,
    pub active: String,
    pub last_sync: String,
}

impl State {
    pub fn load() -> Option<Self> {
        let txt = fs::read_to_string(STATE_FILE)
            .or_else(|_| fs::read_to_string(STATE_BAK))
            .ok()?;
        serde_json::from_str(&txt).ok()
    }

    pub fn save(d: &Driver, active: &Path) -> io::Result<()> {
        Self::save_with_detected(&d.detected_string(), active)
    }

    /// Save state for a non-Driver-enum source (e.g. `--host-nvidia`,
    /// which assembles the farm directly from host paths instead of
    /// going through the `Driver` → nix-build pipeline).
    pub fn save_with_detected(detected: &str, active: &Path) -> io::Result<()> {
        let s = State {
            detected: detected.to_string(),
            active: active.display().to_string(),
            last_sync: Utc::now().to_rfc3339(),
        };
        let json = serde_json::to_string_pretty(&s)?;
        let tmp = format!("{STATE_FILE}.tmp");
        fs::create_dir_all(STATE_DIR)?;
        fs::write(&tmp, &json)?;
        // best-effort: prior state may not exist on first run
        fs::rename(STATE_FILE, STATE_BAK).ok();
        fs::rename(tmp, STATE_FILE)?;
        Ok(())
    }
}
