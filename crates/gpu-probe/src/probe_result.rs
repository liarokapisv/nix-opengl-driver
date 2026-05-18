//! Wire schema for probe results. Serialized as JSON to stdout.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProbeStatus {
    Ok,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub name: String,
    pub vendor: String,
    pub driver: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeResult {
    pub api: String,
    pub status: ProbeStatus,
    pub devices: Vec<DeviceInfo>,
    pub error: Option<String>,
}

impl ProbeResult {
    pub fn ok(api: &str, devices: Vec<DeviceInfo>) -> Self {
        Self {
            api: api.to_string(),
            status: ProbeStatus::Ok,
            devices,
            error: None,
        }
    }

    pub fn failed(api: &str, error: impl Into<String>) -> Self {
        Self {
            api: api.to_string(),
            status: ProbeStatus::Failed,
            devices: vec![],
            error: Some(error.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_ok_with_devices() {
        let r = ProbeResult::ok(
            "vulkan",
            vec![DeviceInfo {
                name: "llvmpipe (LLVM 17)".into(),
                vendor: "Mesa".into(),
                driver: Some("Mesa 24.0".into()),
            }],
        );
        let json = serde_json::to_string(&r).expect("ProbeResult serialization is infallible");
        assert!(json.contains("\"api\":\"vulkan\""));
        assert!(json.contains("\"status\":\"ok\""));
        assert!(json.contains("llvmpipe"));
    }

    #[test]
    fn serializes_failed_with_error() {
        let r = ProbeResult::failed("opencl", "no platforms found");
        let json = serde_json::to_string(&r).expect("ProbeResult serialization is infallible");
        assert!(json.contains("\"status\":\"failed\""));
        assert!(json.contains("no platforms found"));
        assert!(json.contains("\"devices\":[]"));
    }
}
