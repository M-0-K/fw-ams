//! Device tree from CfgMgr32: all present device nodes with parent, container and driver.
//!
//! Only read access, no admin rights needed. Reading happens in two passes: cheap properties
//! for all nodes (~50 ms for 300 nodes), names and driver only for the nodes that matter.

use super::devtree::{filetime_to_date, guid_string, parse_multi_sz, parse_sz, DevNode, DriverInfo};
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_PropertyW, CM_Get_DevNode_Status, CM_Get_Device_ID_ListW, CM_Get_Device_ID_List_SizeW,
    CM_Locate_DevNodeW, CM_GETIDLIST_FILTER_PRESENT, CM_LOCATE_DEVNODE_NORMAL, CR_BUFFER_SMALL, CR_SUCCESS,
    DN_HAS_PROBLEM, DN_STARTED,
};
use windows_sys::Win32::Devices::Properties::{
    DEVPKEY_Device_BusReportedDeviceDesc, DEVPKEY_Device_Class, DEVPKEY_Device_ContainerId,
    DEVPKEY_Device_DeviceDesc, DEVPKEY_Device_DriverDate, DEVPKEY_Device_DriverDesc,
    DEVPKEY_Device_DriverInfPath, DEVPKEY_Device_DriverProvider, DEVPKEY_Device_DriverVersion,
    DEVPKEY_Device_FriendlyName, DEVPKEY_Device_HardwareIds, DEVPKEY_Device_InLocalMachineContainer,
    DEVPKEY_Device_LocationPaths, DEVPKEY_Device_Manufacturer, DEVPKEY_Device_Parent, DEVPKEY_Device_Service,
    DEVPROPTYPE, DEVPROP_TYPE_BOOLEAN, DEVPROP_TYPE_FILETIME, DEVPROP_TYPE_GUID, DEVPROP_TYPE_STRING,
    DEVPROP_TYPE_STRING_LIST,
};
use windows_sys::Win32::Foundation::DEVPROPKEY;

/// Cheap properties of every present node (parent, class, location, container, status).
/// Returns the CfgMgr32 handle of each node for [`fill_details`].
pub fn read_basic() -> Vec<(u32, DevNode)> {
    instance_ids()
        .into_iter()
        .filter_map(|id| {
            let devinst = locate(&id)?;
            Some((devinst, read_basic_node(devinst, id)))
        })
        .collect()
}

/// Instance ids of all present devices
fn instance_ids() -> Vec<String> {
    // The list can grow between the size query and the read (device plugged in): retry
    for _ in 0..3 {
        let mut len = 0u32;
        // SAFETY: valid out pointer, null filter
        let r = unsafe { CM_Get_Device_ID_List_SizeW(&mut len, std::ptr::null(), CM_GETIDLIST_FILTER_PRESENT) };
        if r != CR_SUCCESS {
            log::warn!("CM_Get_Device_ID_List_SizeW failed: {r}");
            return vec![];
        }
        let mut buf = vec![0u16; len as usize];
        // SAFETY: buffer of `len` UTF-16 units
        let r = unsafe {
            CM_Get_Device_ID_ListW(std::ptr::null(), buf.as_mut_ptr(), len, CM_GETIDLIST_FILTER_PRESENT)
        };
        match r {
            CR_SUCCESS => return parse_multi_sz(&buf),
            CR_BUFFER_SMALL => continue,
            _ => {
                log::warn!("CM_Get_Device_ID_ListW failed: {r}");
                return vec![];
            }
        }
    }
    vec![]
}

fn locate(id: &str) -> Option<u32> {
    let wide: Vec<u16> = id.encode_utf16().chain(Some(0)).collect();
    let mut devinst = 0u32;
    // SAFETY: NUL terminated id, valid out pointer
    let r = unsafe { CM_Locate_DevNodeW(&mut devinst, wide.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) };
    (r == CR_SUCCESS).then_some(devinst)
}

fn read_basic_node(devinst: u32, instance_id: String) -> DevNode {
    let (started, problem) = status(devinst);
    DevNode {
        parent: string(devinst, &DEVPKEY_Device_Parent),
        class: string(devinst, &DEVPKEY_Device_Class),
        hardware_ids: string_list(devinst, &DEVPKEY_Device_HardwareIds),
        container_id: guid(devinst, &DEVPKEY_Device_ContainerId),
        in_local_machine: boolean(devinst, &DEVPKEY_Device_InLocalMachineContainer),
        location_paths: string_list(devinst, &DEVPKEY_Device_LocationPaths),
        started,
        problem,
        instance_id,
        ..Default::default()
    }
}

/// Names and driver. Description and manufacturer come from the registry and cost about a
/// millisecond per node, so this runs only for nodes the dock page shows.
pub fn fill_details(devinst: u32, node: &mut DevNode) {
    let s = |key| string(devinst, key);
    node.name = s(&DEVPKEY_Device_FriendlyName).or_else(|| s(&DEVPKEY_Device_DeviceDesc));
    node.bus_name = s(&DEVPKEY_Device_BusReportedDeviceDesc);
    node.manufacturer = s(&DEVPKEY_Device_Manufacturer);
    let driver = DriverInfo {
        provider: s(&DEVPKEY_Device_DriverProvider),
        version: s(&DEVPKEY_Device_DriverVersion),
        date: filetime(devinst, &DEVPKEY_Device_DriverDate).and_then(filetime_to_date),
        inf: s(&DEVPKEY_Device_DriverInfPath),
        service: s(&DEVPKEY_Device_Service),
        description: s(&DEVPKEY_Device_DriverDesc),
    };
    node.driver = (!driver.is_empty()).then_some(driver);
    if node.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("Net")) {
        node.net_guid = super::win_net::net_guid(devinst);
    }
}

/// Negotiated speed of every USB device, keyed by device instance
pub fn usb_links() -> Vec<super::model::UsbLink> {
    use nusb::MaybeFuture;
    let Ok(devices) = nusb::list_devices().wait() else { return vec![] };
    devices
        .map(|d| super::model::UsbLink {
            instance_id: d.instance_id().to_string_lossy().into_owned(),
            speed: crate::source::usb::map_speed(d.speed()),
            usb_version: crate::source::usb::format_bcd(d.usb_version()),
        })
        .collect()
}

fn status(devinst: u32) -> (bool, Option<u32>) {
    let (mut flags, mut problem) = (0u32, 0u32);
    // SAFETY: valid out pointers
    let r = unsafe { CM_Get_DevNode_Status(&mut flags, &mut problem, devinst, 0) };
    if r != CR_SUCCESS {
        return (false, None);
    }
    (flags & DN_STARTED != 0, (flags & DN_HAS_PROBLEM != 0).then_some(problem))
}

/// Raw property value with its type, None when the property is not set
fn property(devinst: u32, key: &DEVPROPKEY) -> Option<(DEVPROPTYPE, Vec<u8>)> {
    let mut ty: DEVPROPTYPE = 0;
    let mut size = 0u32;
    // SAFETY: size query with null buffer
    let r = unsafe { CM_Get_DevNode_PropertyW(devinst, key, &mut ty, std::ptr::null_mut(), &mut size, 0) };
    if r != CR_BUFFER_SMALL || size == 0 {
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    // SAFETY: buffer of `size` bytes
    let r = unsafe { CM_Get_DevNode_PropertyW(devinst, key, &mut ty, buf.as_mut_ptr(), &mut size, 0) };
    if r != CR_SUCCESS {
        return None;
    }
    buf.truncate(size as usize);
    Some((ty, buf))
}

fn utf16(bytes: &[u8]) -> Vec<u16> {
    bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect()
}

fn string(devinst: u32, key: &DEVPROPKEY) -> Option<String> {
    let (ty, buf) = property(devinst, key)?;
    if ty != DEVPROP_TYPE_STRING {
        return None;
    }
    let s = parse_sz(&utf16(&buf)).trim().to_owned();
    (!s.is_empty()).then_some(s)
}

fn string_list(devinst: u32, key: &DEVPROPKEY) -> Vec<String> {
    match property(devinst, key) {
        Some((DEVPROP_TYPE_STRING_LIST, buf)) => parse_multi_sz(&utf16(&buf)),
        _ => vec![],
    }
}

fn guid(devinst: u32, key: &DEVPROPKEY) -> Option<String> {
    let (ty, buf) = property(devinst, key)?;
    let bytes: [u8; 16] = buf.get(..16)?.try_into().ok()?;
    (ty == DEVPROP_TYPE_GUID).then(|| guid_string(&bytes))
}

fn filetime(devinst: u32, key: &DEVPROPKEY) -> Option<u64> {
    let (ty, buf) = property(devinst, key)?;
    let bytes: [u8; 8] = buf.get(..8)?.try_into().ok()?;
    (ty == DEVPROP_TYPE_FILETIME).then(|| u64::from_le_bytes(bytes))
}

fn boolean(devinst: u32, key: &DEVPROPKEY) -> Option<bool> {
    // DEVPROP_BOOLEAN: 0 = false, 0xFF = true
    match property(devinst, key)? {
        (DEVPROP_TYPE_BOOLEAN, buf) => buf.first().map(|&b| b != 0),
        _ => None,
    }
}
