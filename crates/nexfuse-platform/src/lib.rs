//! OS-specific platform adapters and runtime capability reporting.

/// High-level OS capability flags reported honestly at runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlatformCapabilities {
    pub os_name: &'static str,
    pub supports_interface_binding: bool,
    pub supports_wifi_scan: bool,
}

/// Returns compile-time baseline platform identity (runtime API checks land in Phase 3).
pub fn current_platform() -> PlatformCapabilities {
    #[cfg(target_os = "windows")]
    {
        PlatformCapabilities {
            os_name: "windows",
            supports_interface_binding: true,
            supports_wifi_scan: true,
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        PlatformCapabilities {
            os_name: std::env::consts::OS,
            supports_interface_binding: false,
            supports_wifi_scan: false,
        }
    }
}
