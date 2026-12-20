//! OS-specific platform adapters, runtime capability reporting, and native interface binding.

pub mod wifi;

use nexfuse_core::NexFuseError;
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

/// High-level OS capability flags reported honestly at runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformCapabilities {
    pub os_name: &'static str,
    pub supports_interface_binding: bool,
    pub supports_adapter_enumeration: bool,
    pub supports_wifi_scan: bool,
    pub supports_metered_detection: bool,
}

/// Classification of a detected network interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AdapterKind {
    Ethernet,
    WiFi,
    UsbTetherOrMobile,
    Loopback,
    Other,
}

/// Reported cost/metering policy of an interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MeteredStatus {
    Unmetered,
    Metered,
    Unknown,
}

/// Snapshot metadata for one OS network adapter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkAdapterInfo {
    pub stable_id: String,
    pub friendly_name: String,
    pub description: String,
    pub interface_index: u32,
    pub kind: AdapterKind,
    pub is_up: bool,
    pub link_speed_bps: u64,
    pub ipv4_addresses: Vec<Ipv4Addr>,
    pub ipv6_addresses: Vec<Ipv6Addr>,
    pub metered: MeteredStatus,
}

/// Returns compile-time baseline platform capabilities.
pub fn current_platform() -> PlatformCapabilities {
    #[cfg(target_os = "windows")]
    {
        PlatformCapabilities {
            os_name: "windows",
            supports_interface_binding: true,
            supports_adapter_enumeration: true,
            supports_wifi_scan: true, // Native Wi-Fi API planned in Phase 3b hardware test
            supports_metered_detection: false, // WinRT NetworkCostType integration deferred (P1)
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        PlatformCapabilities {
            os_name: std::env::consts::OS,
            supports_interface_binding: false,
            supports_adapter_enumeration: false,
            supports_wifi_scan: false,
            supports_metered_detection: false,
        }
    }
}

/// Enumerates local network adapters using official OS APIs (`GetAdaptersAddresses` on Windows).
/// Never modifies routing tables, firewalls, or adapter configuration.
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
pub fn enumerate_adapters() -> Result<Vec<NetworkAdapterInfo>, NexFuseError> {
    use std::ffi::CStr;
    use windows_sys::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, NO_ERROR};
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetAdaptersAddresses, GAA_FLAG_INCLUDE_PREFIX, IP_ADAPTER_ADDRESSES_LH,
    };
    use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use windows_sys::Win32::Networking::WinSock::{
        AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR_IN, SOCKADDR_IN6,
    };

    const IF_TYPE_ETHERNET_CSMACD: u32 = 6;
    const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;
    const IF_TYPE_IEEE80211: u32 = 71;
    const IF_TYPE_WWANPP: u32 = 243;
    const IF_TYPE_WWANPP2: u32 = 244;

    let mut buf_len: u32 = 32 * 1024;
    let mut buf: Vec<u8> = vec![0u8; buf_len as usize];

    let mut ret = unsafe {
        GetAdaptersAddresses(
            AF_UNSPEC as u32,
            GAA_FLAG_INCLUDE_PREFIX,
            std::ptr::null(),
            buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH,
            &mut buf_len,
        )
    };
    if ret == ERROR_BUFFER_OVERFLOW {
        buf.resize(buf_len as usize, 0u8);
        ret = unsafe {
            GetAdaptersAddresses(
                AF_UNSPEC as u32,
                GAA_FLAG_INCLUDE_PREFIX,
                std::ptr::null(),
                buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH,
                &mut buf_len,
            )
        };
    }
    if ret != NO_ERROR {
        return Err(NexFuseError::Io(std::io::Error::from_raw_os_error(
            ret as i32,
        )));
    }

    let mut out = Vec::new();
    let mut cur = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    while !cur.is_null() {
        let a = unsafe { &*cur };
        let stable_id = if !a.AdapterName.is_null() {
            unsafe { CStr::from_ptr(a.AdapterName as *const i8) }
                .to_string_lossy()
                .to_string()
        } else {
            format!("if-{}", unsafe { a.Anonymous1.Anonymous.IfIndex })
        };
        let friendly_name = wide_ptr_to_string(a.FriendlyName);
        let description = wide_ptr_to_string(a.Description);
        let if_index = unsafe { a.Anonymous1.Anonymous.IfIndex };
        let desc_lower = description.to_ascii_lowercase();
        let kind = match a.IfType {
            IF_TYPE_SOFTWARE_LOOPBACK => AdapterKind::Loopback,
            IF_TYPE_IEEE80211 => AdapterKind::WiFi,
            IF_TYPE_WWANPP | IF_TYPE_WWANPP2 => AdapterKind::UsbTetherOrMobile,
            IF_TYPE_ETHERNET_CSMACD
                if desc_lower.contains("rndis")
                    || desc_lower.contains("usb") && desc_lower.contains("tether")
                    || desc_lower.contains("remote ndis") =>
            {
                AdapterKind::UsbTetherOrMobile
            }
            IF_TYPE_ETHERNET_CSMACD => AdapterKind::Ethernet,
            _ => AdapterKind::Other,
        };
        let is_up = a.OperStatus == IfOperStatusUp;
        let link_speed_bps = a.TransmitLinkSpeed;

        let mut ipv4_addresses = Vec::new();
        let mut ipv6_addresses = Vec::new();
        let mut unicast = a.FirstUnicastAddress;
        while !unicast.is_null() {
            let ua = unsafe { &*unicast };
            let sa = ua.Address.lpSockaddr;
            if !sa.is_null() {
                let family = unsafe { (*sa).sa_family };
                if family == AF_INET {
                    let sin = unsafe { &*(sa as *const SOCKADDR_IN) };
                    let octets = unsafe { sin.sin_addr.S_un.S_un_b };
                    ipv4_addresses.push(Ipv4Addr::new(
                        octets.s_b1,
                        octets.s_b2,
                        octets.s_b3,
                        octets.s_b4,
                    ));
                } else if family == AF_INET6 {
                    let sin6 = unsafe { &*(sa as *const SOCKADDR_IN6) };
                    let bytes = unsafe { sin6.sin6_addr.u.Byte };
                    ipv6_addresses.push(Ipv6Addr::from(bytes));
                }
            }
            unicast = ua.Next;
        }

        // Default conservatively: cellular/tether unknown/metered unless confirmed unmetered.
        let metered = match kind {
            AdapterKind::UsbTetherOrMobile => MeteredStatus::Unknown,
            AdapterKind::Loopback => MeteredStatus::Unmetered,
            _ => MeteredStatus::Unknown,
        };

        out.push(NetworkAdapterInfo {
            stable_id,
            friendly_name,
            description,
            interface_index: if_index,
            kind,
            is_up,
            link_speed_bps,
            ipv4_addresses,
            ipv6_addresses,
            metered,
        });
        cur = a.Next;
    }

    Ok(out)
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
fn wide_ptr_to_string(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    unsafe {
        while *ptr.add(len) != 0 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
    }
}

#[cfg(not(target_os = "windows"))]
pub fn enumerate_adapters() -> Result<Vec<NetworkAdapterInfo>, NexFuseError> {
    Ok(Vec::new())
}

/// Opens a TCP socket bound to `local_ip` and, on Windows when `if_index > 0`, pins egress
/// using official Winsock `IP_UNICAST_IF` / `IPV6_UNICAST_IF` socket options.
#[allow(unsafe_code)]
pub fn create_bound_tcp_socket(
    local_ip: IpAddr,
    if_index: Option<u32>,
) -> Result<socket2::Socket, NexFuseError> {
    use socket2::{Domain, Protocol, Socket, Type};
    let domain = match local_ip {
        IpAddr::V4(_) => Domain::IPV4,
        IpAddr::V6(_) => Domain::IPV6,
    };
    let socket = Socket::new(domain, Type::STREAM, Some(Protocol::TCP))?;
    socket.set_nonblocking(true)?;
    socket.bind(&SocketAddr::new(local_ip, 0).into())?;

    #[cfg(target_os = "windows")]
    if let Some(idx) = if_index {
        if idx > 0 {
            use std::os::windows::io::AsRawSocket;
            use windows_sys::Win32::Networking::WinSock::{
                setsockopt, IPPROTO_IP, IPPROTO_IPV6, IPV6_UNICAST_IF, IP_UNICAST_IF,
            };
            let raw = socket.as_raw_socket() as usize;
            let (level, optname, val_bytes) = match local_ip {
                // Per MSDN: IP_UNICAST_IF takes interface index in network byte order (big-endian).
                IpAddr::V4(_) => (IPPROTO_IP, IP_UNICAST_IF, idx.to_be_bytes()),
                // Per MSDN: IPV6_UNICAST_IF takes interface index in host byte order.
                IpAddr::V6(_) => (IPPROTO_IPV6, IPV6_UNICAST_IF, idx.to_ne_bytes()),
            };
            let rc = unsafe {
                setsockopt(
                    raw,
                    level,
                    optname,
                    val_bytes.as_ptr(),
                    val_bytes.len() as i32,
                )
            };
            if rc != 0 {
                return Err(NexFuseError::Io(std::io::Error::last_os_error()));
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = if_index;

    Ok(socket)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enumerate_adapters_returns_real_list_on_windows() {
        let adapters = enumerate_adapters().unwrap();
        #[cfg(target_os = "windows")]
        assert!(
            !adapters.is_empty(),
            "expected at least one Windows adapter"
        );
        #[cfg(not(target_os = "windows"))]
        let _ = adapters;
    }

    #[test]
    fn binds_loopback_socket_cleanly() {
        let _sock = create_bound_tcp_socket(IpAddr::V4(Ipv4Addr::LOCALHOST), None).unwrap();
    }
}
