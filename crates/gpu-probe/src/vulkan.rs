//! Vulkan probe: ash::Entry::load → vkCreateInstance → enumeratePhysicalDevices.

use crate::probe_result::{DeviceInfo, ProbeResult};
use ash::vk;
use std::ffi::CStr;

pub fn probe() -> ProbeResult {
    let entry = match unsafe { ash::Entry::load() } {
        Ok(e) => e,
        Err(e) => return ProbeResult::failed("vulkan", format!("Entry::load failed: {e}")),
    };

    let app_info = vk::ApplicationInfo::default()
        .application_name(c"gpu-probe")
        .application_version(0)
        .engine_name(c"gpu-probe")
        .engine_version(0)
        .api_version(vk::API_VERSION_1_0);

    let create_info = vk::InstanceCreateInfo::default().application_info(&app_info);

    let instance = match unsafe { entry.create_instance(&create_info, None) } {
        Ok(i) => i,
        Err(e) => return ProbeResult::failed("vulkan", format!("vkCreateInstance failed: {e}")),
    };

    let phys = match unsafe { instance.enumerate_physical_devices() } {
        Ok(p) => p,
        Err(e) => {
            unsafe { instance.destroy_instance(None) };
            return ProbeResult::failed(
                "vulkan",
                format!("enumerate_physical_devices failed: {e}"),
            );
        }
    };

    let mut devices = Vec::with_capacity(phys.len());
    for pd in &phys {
        let props = unsafe { instance.get_physical_device_properties(*pd) };
        let name = unsafe { CStr::from_ptr(props.device_name.as_ptr()) }
            .to_string_lossy()
            .into_owned();
        let vendor = format!("0x{:04x}", props.vendor_id);
        let driver = Some(format!("apiVersion={}", props.api_version));
        devices.push(DeviceInfo {
            name,
            vendor,
            driver,
        });
    }

    unsafe { instance.destroy_instance(None) };

    if devices.is_empty() {
        ProbeResult::failed("vulkan", "no physical devices enumerated")
    } else {
        ProbeResult::ok("vulkan", devices)
    }
}
