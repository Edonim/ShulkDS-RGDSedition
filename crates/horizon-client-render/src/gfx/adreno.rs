// Copyright (c) 2026 Ludovic Marie and the Horizon contributors.
// SPDX-License-Identifier: MIT
// Adapted from Vasysik/horizon-android; see THIRD_PARTY_NOTICES.md and LICENSE.
//! What only Adreno on Android's Vulkan takes: the GPU Vasysik's Android fork measured these
//! paths on (an Adreno 710). Every other GPU keeps the usual pipelines and draw order.

/// Adreno on Android's Vulkan.
pub(super) fn adreno_vulkan(info: &wgpu::AdapterInfo) -> bool {
    cfg!(target_os = "android")
        && info.backend == wgpu::Backend::Vulkan
        && info.name.contains("Adreno")
}

#[cfg(test)]
mod tests {
    #[cfg(not(target_os = "android"))]
    #[test]
    fn no_gpu_takes_these_paths_off_android() {
        let info = wgpu::AdapterInfo {
            name: "Adreno (TM) 710".into(),
            vendor: 0,
            device: 0,
            device_type: wgpu::DeviceType::IntegratedGpu,
            device_pci_bus_id: String::new(),
            driver: String::new(),
            driver_info: String::new(),
            backend: wgpu::Backend::Vulkan,
            subgroup_min_size: 0,
            subgroup_max_size: 0,
            transient_saves_memory: None,
            limit_bucket: None,
        };
        assert!(!super::adreno_vulkan(&info));
    }
}
