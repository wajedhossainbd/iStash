//! The connection Windows sends traffic through: kind (Wi-Fi, Ethernet), local address and router, from
//! GetAdaptersAddresses. Read only, nothing goes online.

use serde_json::{json, Value};
use std::net::Ipv4Addr;
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GAA_FLAG_INCLUDE_GATEWAYS, IP_ADAPTER_ADDRESSES_LH,
};
use windows_sys::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN, SOCKET_ADDRESS};

fn v4(a: &SOCKET_ADDRESS) -> Option<Ipv4Addr> {
    if a.lpSockaddr.is_null() {
        return None;
    }
    // SAFETY: an AF_INET socket address is a SOCKADDR_IN.
    unsafe {
        if (*a.lpSockaddr).sa_family != AF_INET {
            return None;
        }
        let s = &*(a.lpSockaddr as *const SOCKADDR_IN);
        Some(Ipv4Addr::from(u32::from_be(s.sin_addr.S_un.S_addr)))
    }
}

pub fn info() -> Value {
    let mut size = 32_000u32;
    let mut buf = vec![0u64; size as usize / 8]; // u64 for the struct's alignment
                                                 // SAFETY: the buffer holds `size` bytes; the call fills a linked list inside it.
    let r = unsafe {
        GetAdaptersAddresses(
            AF_INET as u32,
            GAA_FLAG_INCLUDE_GATEWAYS,
            std::ptr::null(),
            buf.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if r != 0 {
        return Value::Null;
    }
    let mut best: Option<(u32, Value)> = None;
    let mut p = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    // SAFETY: walking the list the call wrote, read only.
    unsafe {
        while !p.is_null() {
            let a = &*p;
            p = a.Next;
            if a.OperStatus != 1 || a.FirstGatewayAddress.is_null() || a.FirstUnicastAddress.is_null() {
                continue;
            }
            let (Some(gw), Some(ip)) = (v4(&(*a.FirstGatewayAddress).Address), v4(&(*a.FirstUnicastAddress).Address))
            else {
                continue;
            };
            let name = {
                let mut n = 0;
                while *a.FriendlyName.add(n) != 0 {
                    n += 1;
                }
                String::from_utf16_lossy(std::slice::from_raw_parts(a.FriendlyName, n))
            };
            let kind = match a.IfType {
                71 => "Wi-Fi".to_string(),
                6 => "Ethernet".to_string(),
                243 | 244 => "Mobile broadband".to_string(),
                _ => name.clone(),
            };
            let v = json!({ "iface": name, "kind": kind, "ip": ip.to_string(), "gateway": gw.to_string() });
            if best.as_ref().is_none_or(|(m, _)| a.Ipv4Metric < *m) {
                best = Some((a.Ipv4Metric, v));
            }
        }
    }
    best.map_or(Value::Null, |(_, v)| v)
}
