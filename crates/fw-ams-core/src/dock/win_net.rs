//! Network adapters from the IP helper (link state, speed, MAC, IPv4) and the interface GUID
//! of a network device node, to tie the two together.

use super::model::RawNetAdapter;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Open_DevNode_Key, RegDisposition_OpenExisting, CM_REGISTRY_SOFTWARE, CR_SUCCESS,
};
use windows_sys::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_SUCCESS};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GAA_FLAG_INCLUDE_ALL_INTERFACES, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER,
    GAA_FLAG_SKIP_MULTICAST, IP_ADAPTER_ADDRESSES_LH,
};
use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_UNSPEC};
use windows_sys::Win32::System::Registry::{RegCloseKey, RegGetValueW, HKEY, KEY_READ, RRF_RT_REG_SZ};

pub fn read_adapters() -> Vec<RawNetAdapter> {
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER | GAA_FLAG_INCLUDE_ALL_INTERFACES;
    let mut size = 16 * 1024u32;
    for _ in 0..3 {
        // u64 buffer keeps the structs aligned
        let mut buf = vec![0u64; (size as usize).div_ceil(8)];
        let first = buf.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        // SAFETY: buffer of `size` bytes, aligned for the struct
        let r = unsafe { GetAdaptersAddresses(AF_UNSPEC as u32, flags, std::ptr::null(), first, &mut size) };
        match r {
            ERROR_SUCCESS => return collect(first),
            ERROR_BUFFER_OVERFLOW => continue,
            e => {
                log::warn!("GetAdaptersAddresses failed: {e}");
                return vec![];
            }
        }
    }
    vec![]
}

fn collect(mut cur: *const IP_ADAPTER_ADDRESSES_LH) -> Vec<RawNetAdapter> {
    let mut out = vec![];
    // SAFETY: linked list filled by GetAdaptersAddresses, valid while `buf` lives
    while let Some(a) = unsafe { cur.as_ref() } {
        let speed = a.ReceiveLinkSpeed.max(a.TransmitLinkSpeed);
        out.push(RawNetAdapter {
            guid: unsafe { cstr(a.AdapterName) }.unwrap_or_default(),
            name: unsafe { wstr(a.FriendlyName) },
            description: unsafe { wstr(a.Description) },
            mac: (a.PhysicalAddressLength == 6).then(|| {
                a.PhysicalAddress[..6].iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join("-")
            }),
            up: a.OperStatus == IfOperStatusUp,
            // u64::MAX means unknown
            speed_bps: (speed > 0 && speed != u64::MAX).then_some(speed),
            ipv4: unsafe { ipv4(a) },
        });
        cur = a.Next;
    }
    out
}

/// # Safety
/// `p` is null or a NUL terminated string
unsafe fn cstr(p: *const u8) -> Option<String> {
    (!p.is_null()).then(|| unsafe { std::ffi::CStr::from_ptr(p.cast()) }.to_string_lossy().into_owned())
}

/// # Safety
/// `p` is null or a NUL terminated UTF-16 string
unsafe fn wstr(p: *const u16) -> Option<String> {
    if p.is_null() {
        return None;
    }
    let len = (0..).take_while(|&i| unsafe { *p.add(i) } != 0).count();
    let s = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, len) });
    (!s.is_empty()).then_some(s)
}

/// # Safety
/// `a` comes from GetAdaptersAddresses
unsafe fn ipv4(a: &IP_ADAPTER_ADDRESSES_LH) -> Vec<String> {
    let mut out = vec![];
    let mut u = a.FirstUnicastAddress;
    while let Some(addr) = unsafe { u.as_ref() } {
        let sa = addr.Address.lpSockaddr;
        // sockaddr_in: family (u16), port (u16), address (4 bytes)
        if !sa.is_null() && unsafe { (*sa).sa_family } == AF_INET {
            let b = unsafe { std::slice::from_raw_parts(sa.cast::<u8>(), 8) };
            out.push(format!("{}.{}.{}.{}", b[4], b[5], b[6], b[7]));
        }
        u = addr.Next;
    }
    out
}

/// Interface GUID of a network device node (`NetCfgInstanceId` in its driver key)
pub fn net_guid(devinst: u32) -> Option<String> {
    let mut key: HKEY = std::ptr::null_mut();
    // SAFETY: valid out pointer, read access only
    let r = unsafe {
        CM_Open_DevNode_Key(devinst, KEY_READ, 0, RegDisposition_OpenExisting, &mut key, CM_REGISTRY_SOFTWARE)
    };
    if r != CR_SUCCESS {
        return None;
    }
    let name: Vec<u16> = "NetCfgInstanceId".encode_utf16().chain(Some(0)).collect();
    let mut buf = [0u16; 64];
    let mut len = std::mem::size_of_val(&buf) as u32;
    // SAFETY: buffer and its byte length are valid, key is open
    let r = unsafe {
        RegGetValueW(
            key,
            std::ptr::null(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut len,
        )
    };
    // SAFETY: key was opened above
    unsafe { RegCloseKey(key) };
    (r == ERROR_SUCCESS).then(|| super::devtree::parse_sz(&buf)).filter(|s| !s.is_empty())
}
