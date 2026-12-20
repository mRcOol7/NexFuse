//! Read-only Windows Native Wi-Fi (`wlanapi.dll`) enumeration and available-network scan.
//! Never disconnects adapters, changes credentials, modifies routing, or bypasses OS permissions.

use nexfuse_core::NexFuseError;
use serde::{Deserialize, Serialize};

/// Wireless interface descriptor reported by `WlanEnumInterfaces`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WifiInterfaceInfo {
    pub description: String,
    pub state_code: i32,
}

/// Visible Wi-Fi network entry reported by `WlanGetAvailableNetworkList`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WifiNetworkInfo {
    pub interface_description: String,
    pub ssid: String,
    pub signal_quality_pct: u32,
    pub security_enabled: bool,
    pub is_connected: bool,
}

/// Enumerates physical Wi-Fi interfaces via official `WlanOpenHandle` + `WlanEnumInterfaces`.
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
pub fn list_wifi_interfaces() -> Result<Vec<WifiInterfaceInfo>, NexFuseError> {
    use windows_sys::Win32::NetworkManagement::WiFi::{
        WlanCloseHandle, WlanEnumInterfaces, WlanFreeMemory, WlanOpenHandle,
        WLAN_INTERFACE_INFO_LIST,
    };

    let mut negotiated_version = 0u32;
    let mut handle = std::ptr::null_mut();
    let rc = unsafe { WlanOpenHandle(2, std::ptr::null(), &mut negotiated_version, &mut handle) };
    if rc != 0 {
        return Err(NexFuseError::Io(std::io::Error::from_raw_os_error(
            rc as i32,
        )));
    }

    let mut list_ptr: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
    let enum_rc = unsafe { WlanEnumInterfaces(handle, std::ptr::null(), &mut list_ptr) };
    let mut out = Vec::new();
    if enum_rc == 0 && !list_ptr.is_null() {
        let count = unsafe { (*list_ptr).dwNumberOfItems as usize };
        let items =
            unsafe { std::slice::from_raw_parts((*list_ptr).InterfaceInfo.as_ptr(), count) };
        for it in items {
            let end = it
                .strInterfaceDescription
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(it.strInterfaceDescription.len());
            let description = String::from_utf16_lossy(&it.strInterfaceDescription[..end]);
            out.push(WifiInterfaceInfo {
                description,
                state_code: it.isState,
            });
        }
        unsafe { WlanFreeMemory(list_ptr as *const core::ffi::c_void) };
    }
    unsafe { WlanCloseHandle(handle, std::ptr::null()) };
    if enum_rc != 0 {
        return Err(NexFuseError::Io(std::io::Error::from_raw_os_error(
            enum_rc as i32,
        )));
    }
    Ok(out)
}

/// Scans cached/available Wi-Fi networks via `WlanGetAvailableNetworkList` (read-only).
/// Respects Windows Location privacy consent — returns clear error if access is denied.
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
pub fn scan_wifi_networks() -> Result<Vec<WifiNetworkInfo>, NexFuseError> {
    use windows_sys::Win32::NetworkManagement::WiFi::{
        WlanCloseHandle, WlanEnumInterfaces, WlanFreeMemory, WlanGetAvailableNetworkList,
        WlanOpenHandle, WLAN_AVAILABLE_NETWORK_CONNECTED, WLAN_AVAILABLE_NETWORK_LIST,
        WLAN_INTERFACE_INFO_LIST,
    };

    let mut negotiated_version = 0u32;
    let mut handle = std::ptr::null_mut();
    let rc = unsafe { WlanOpenHandle(2, std::ptr::null(), &mut negotiated_version, &mut handle) };
    if rc != 0 {
        return Err(NexFuseError::Io(std::io::Error::from_raw_os_error(
            rc as i32,
        )));
    }

    let mut list_ptr: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
    let enum_rc = unsafe { WlanEnumInterfaces(handle, std::ptr::null(), &mut list_ptr) };
    let mut networks = Vec::new();
    let mut scan_err: Option<u32> = None;

    if enum_rc == 0 && !list_ptr.is_null() {
        let count = unsafe { (*list_ptr).dwNumberOfItems as usize };
        let items =
            unsafe { std::slice::from_raw_parts((*list_ptr).InterfaceInfo.as_ptr(), count) };
        for it in items {
            let end = it
                .strInterfaceDescription
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(it.strInterfaceDescription.len());
            let if_desc = String::from_utf16_lossy(&it.strInterfaceDescription[..end]);

            let mut net_list_ptr: *mut WLAN_AVAILABLE_NETWORK_LIST = std::ptr::null_mut();
            let nrc = unsafe {
                WlanGetAvailableNetworkList(
                    handle,
                    &it.InterfaceGuid,
                    0,
                    std::ptr::null(),
                    &mut net_list_ptr,
                )
            };
            if nrc != 0 {
                scan_err = Some(nrc);
                continue;
            }
            if !net_list_ptr.is_null() {
                let ncount = unsafe { (*net_list_ptr).dwNumberOfItems as usize };
                let nets =
                    unsafe { std::slice::from_raw_parts((*net_list_ptr).Network.as_ptr(), ncount) };
                for net in nets {
                    let slen = (net.dot11Ssid.uSSIDLength as usize).min(32);
                    let ssid = String::from_utf8_lossy(&net.dot11Ssid.ucSSID[..slen]).to_string();
                    networks.push(WifiNetworkInfo {
                        interface_description: if_desc.clone(),
                        ssid,
                        signal_quality_pct: net.wlanSignalQuality,
                        security_enabled: net.bSecurityEnabled != 0,
                        is_connected: (net.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED) != 0,
                    });
                }
                unsafe { WlanFreeMemory(net_list_ptr as *const core::ffi::c_void) };
            }
        }
        unsafe { WlanFreeMemory(list_ptr as *const core::ffi::c_void) };
    }
    unsafe { WlanCloseHandle(handle, std::ptr::null()) };

    if enum_rc != 0 {
        return Err(NexFuseError::Io(std::io::Error::from_raw_os_error(
            enum_rc as i32,
        )));
    }
    if networks.is_empty() {
        if let Some(code) = scan_err {
            return Err(NexFuseError::Io(std::io::Error::from_raw_os_error(
                code as i32,
            )));
        }
    }
    Ok(networks)
}

#[cfg(not(target_os = "windows"))]
pub fn list_wifi_interfaces() -> Result<Vec<WifiInterfaceInfo>, NexFuseError> {
    Ok(Vec::new())
}

#[cfg(not(target_os = "windows"))]
pub fn scan_wifi_networks() -> Result<Vec<WifiNetworkInfo>, NexFuseError> {
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_wifi_interfaces_runs_without_panic() {
        // Succeeds with real list on Windows Wi-Fi hosts, or clean OS error when service absent.
        let _ = list_wifi_interfaces();
    }
}
