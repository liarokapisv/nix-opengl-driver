//! OpenCL probe: enumerate platforms and devices via libOpenCL.

use crate::probe_result::{DeviceInfo, ProbeResult};
use opencl3::device::{Device, CL_DEVICE_TYPE_ALL};
use opencl3::platform::get_platforms;

pub fn probe() -> ProbeResult {
    let platforms = match get_platforms() {
        Ok(p) => p,
        Err(e) => return ProbeResult::failed("opencl", format!("get_platforms failed: {e}")),
    };
    if platforms.is_empty() {
        return ProbeResult::failed("opencl", "no OpenCL platforms found");
    }

    let mut devices = Vec::new();
    for plat in &platforms {
        let plat_name = plat.name().unwrap_or_default();
        let dev_ids = match plat.get_devices(CL_DEVICE_TYPE_ALL) {
            Ok(d) => d,
            Err(_) => continue,
        };
        for id in dev_ids {
            let dev = Device::new(id);
            let name = dev.name().unwrap_or_default();
            let vendor = dev.vendor().unwrap_or_default();
            let driver = dev.driver_version().ok();
            devices.push(DeviceInfo {
                name: format!("{name} (on {plat_name})"),
                vendor,
                driver,
            });
        }
    }

    if devices.is_empty() {
        ProbeResult::failed("opencl", "platforms present but no devices enumerated")
    } else {
        ProbeResult::ok("opencl", devices)
    }
}
