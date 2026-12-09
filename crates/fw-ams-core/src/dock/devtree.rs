//! Plug and play device tree: every present device with its parent, container and driver.
//!
//! This is the raw material of the dock page: a dock is a subtree below one USB-C slot, and the
//! driver of each node is what the user wants to see. On Windows the tree comes from CfgMgr32
//! (see `windows.rs`); other platforms return an empty tree for now.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One device node (one function of a physical device, e.g. a hub, a NIC, an audio interface).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DevNode {
    /// Windows instance id, e.g. `USB\VID_0BDA&PID_8153\000001`
    pub instance_id: String,
    /// Instance id of the parent node
    pub parent: Option<String>,
    /// Friendly name, else device description
    pub name: Option<String>,
    /// Product string the device reports itself (USB iProduct), often more precise than `name`
    pub bus_name: Option<String>,
    /// Setup class, e.g. "Net", "USB", "Monitor", "MEDIA"
    pub class: Option<String>,
    pub manufacturer: Option<String>,
    /// "vvvv:pppp" for USB/USB4 devices, "vvvv:dddd" for PCI devices
    pub hw_id: Option<String>,
    pub hardware_ids: Vec<String>,
    /// Groups all functions of one physical device (a dock's built-in NIC shares its hub's id)
    pub container_id: Option<String>,
    /// The node belongs to the laptop itself, not to an external device
    pub in_local_machine: Option<bool>,
    pub location_paths: Vec<String>,
    /// USB root port as ACPI path tail ("XHC0.PRT2"), inherited from the parent when the node
    /// has no location path of its own (interfaces, child functions)
    pub root_port: Option<String>,
    /// Driver loaded and device running
    pub started: bool,
    /// Device manager problem code (e.g. 28 = no driver installed, 43 = device reported a fault)
    pub problem: Option<u32>,
    pub driver: Option<DriverInfo>,
    /// Interface GUID of a network adapter, ties it to its IP helper entry
    pub net_guid: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DriverInfo {
    /// e.g. "Microsoft", "Realtek", "DisplayLink"
    pub provider: Option<String>,
    pub version: Option<String>,
    /// ISO date "YYYY-MM-DD"
    pub date: Option<String>,
    /// INF file in the driver store, e.g. "oem42.inf" or "usb.inf"
    pub inf: Option<String>,
    /// Kernel service, e.g. "rtux64w10"
    pub service: Option<String>,
    pub description: Option<String>,
}

impl DriverInfo {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The driver ships with Windows (no vendor driver installed)
    pub fn is_inbox(&self) -> bool {
        self.provider.as_deref().is_some_and(|p| p.eq_ignore_ascii_case("Microsoft"))
    }
}

/// All present device nodes. Order is the enumeration order of the OS.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DeviceTree {
    pub nodes: Vec<DevNode>,
}

impl DeviceTree {
    /// Builds the tree and fills derived fields (`hw_id`, inherited `root_port`).
    pub fn new(mut nodes: Vec<DevNode>) -> Self {
        for n in &mut nodes {
            if n.hw_id.is_none() {
                n.hw_id = hw_id(&n.instance_id);
            }
            if n.root_port.is_none() {
                n.root_port = n
                    .location_paths
                    .iter()
                    .find_map(|p| crate::source::usb::acpi_root_port_windows(p));
            }
        }
        inherit_root_ports(&mut nodes);
        Self { nodes }
    }

    pub fn get(&self, instance_id: &str) -> Option<&DevNode> {
        self.nodes.iter().find(|n| n.instance_id.eq_ignore_ascii_case(instance_id))
    }

    pub fn children(&self, instance_id: &str) -> Vec<&DevNode> {
        self.nodes
            .iter()
            .filter(|n| n.parent.as_deref().is_some_and(|p| p.eq_ignore_ascii_case(instance_id)))
            .collect()
    }

    /// All nodes below `instance_id` in pre-order (a parent right before its children),
    /// without the node itself
    pub fn descendants(&self, instance_id: &str) -> Vec<&DevNode> {
        let mut out = Vec::new();
        self.walk(instance_id, &mut out);
        out
    }

    fn walk<'a>(&'a self, instance_id: &str, out: &mut Vec<&'a DevNode>) {
        for child in self.children(instance_id) {
            // Guard against cycles in broken input
            if out.len() >= self.nodes.len() {
                return;
            }
            out.push(child);
            self.walk(&child.instance_id, out);
        }
    }

    /// Nodes the dock page can show: everything behind a USB root port or a USB4 router, plus
    /// network adapters, displays and monitors. Wireless devices paired through a Bluetooth
    /// radio are not attached to any slot and are left out. Same order as `nodes`.
    pub fn wants_details(&self) -> Vec<bool> {
        let mut wanted: Vec<bool> = self
            .nodes
            .iter()
            .map(|n| {
                n.root_port.is_some()
                    || is_usb4_router(n)
                    || n.class.as_deref().is_some_and(|c| {
                        ["Net", "Monitor", "Display"].iter().any(|k| c.eq_ignore_ascii_case(k))
                    })
            })
            .collect();
        let mut attached = Vec::new();
        let mut wireless = Vec::new();
        for n in &self.nodes {
            let tunnel = self.is_tunnel_top(n);
            if tunnel {
                attached.push(n.instance_id.clone());
            }
            if tunnel || is_usb4_router(n) {
                attached.extend(self.descendants(&n.instance_id).iter().map(|d| d.instance_id.clone()));
            }
            if is_bluetooth_radio(n) {
                wireless.extend(self.descendants(&n.instance_id).iter().map(|d| d.instance_id.clone()));
            }
        }
        for (n, w) in self.nodes.iter().zip(wanted.iter_mut()) {
            let has = |list: &[String]| list.iter().any(|id| id.eq_ignore_ascii_case(&n.instance_id));
            if has(&attached) {
                *w = true;
            }
            if has(&wireless) {
                *w = false;
            }
        }
        wanted
    }

    /// Topmost PCI device reached through a USB4/Thunderbolt tunnel: an external PCI device
    /// (not in the laptop's own container) whose parent belongs to the laptop. A Thunderbolt
    /// dock's PCIe switch shows up like this, with its USB controller and NIC below.
    pub fn is_tunnel_top(&self, n: &DevNode) -> bool {
        let external = |n: &DevNode| n.in_local_machine == Some(false);
        n.instance_id.to_ascii_uppercase().starts_with(r"PCI\")
            && external(n)
            && !n.parent.as_deref().and_then(|p| self.get(p)).is_some_and(external)
    }

    /// Depth of a node below the topmost ancestor present in the tree
    pub fn depth(&self, instance_id: &str) -> usize {
        let mut depth = 0;
        let mut cur = self.get(instance_id).and_then(|n| n.parent.as_deref()).and_then(|p| self.get(p));
        while let Some(node) = cur {
            depth += 1;
            if depth > self.nodes.len() {
                break;
            }
            cur = node.parent.as_deref().and_then(|p| self.get(p));
        }
        depth
    }
}

/// Reads the current device tree of the OS. Names and drivers are filled for the nodes
/// [`DeviceTree::wants_details`] selects, or for all nodes with `full`.
pub fn read(full: bool) -> DeviceTree {
    #[cfg(windows)]
    {
        let (handles, nodes): (Vec<u32>, Vec<DevNode>) = super::windows::read_basic().into_iter().unzip();
        let mut tree = DeviceTree::new(nodes);
        let wanted = tree.wants_details();
        for ((node, devinst), want) in tree.nodes.iter_mut().zip(handles).zip(wanted) {
            if full || want {
                super::windows::fill_details(devinst, node);
            }
        }
        tree
    }
    #[cfg(not(windows))]
    {
        let _ = full;
        DeviceTree::default()
    }
}

/// Host side USB4 router; docks and USB4/Thunderbolt devices enumerate below it
pub fn is_usb4_router(n: &DevNode) -> bool {
    n.instance_id.to_ascii_uppercase().starts_with(r"USB4\ROOT_DEVICE_ROUTER")
}

/// USB Bluetooth adapter; its children are paired wireless devices, not USB devices
pub fn is_bluetooth_radio(n: &DevNode) -> bool {
    n.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("Bluetooth"))
        && n.instance_id.to_ascii_uppercase().starts_with(r"USB\")
}

/// Nodes without a location path of their own (USB interfaces `MI_xx`, functions of a
/// composite device) take the root port of their parent.
fn inherit_root_ports(nodes: &mut [DevNode]) {
    // Parents usually come before their children, but not always: repeat until stable.
    for _ in 0..16 {
        let mut changed = false;
        for i in 0..nodes.len() {
            if nodes[i].root_port.is_some() {
                continue;
            }
            let Some(parent) = nodes[i].parent.clone() else { continue };
            let inherited = nodes
                .iter()
                .find(|n| n.instance_id.eq_ignore_ascii_case(&parent))
                .and_then(|p| p.root_port.clone());
            if inherited.is_some() {
                nodes[i].root_port = inherited;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}

/// "USB\VID_0BDA&PID_8153&MI_00\..." -> "0bda:8153", "PCI\VEN_8086&DEV_15F2&..." -> "8086:15f2"
pub fn hw_id(instance_id: &str) -> Option<String> {
    let upper = instance_id.to_ascii_uppercase();
    let field = |key: &str| -> Option<u16> {
        let start = upper.find(key)? + key.len();
        let hex: String = upper[start..].chars().take_while(|c| c.is_ascii_hexdigit()).take(4).collect();
        (hex.len() == 4).then(|| u16::from_str_radix(&hex, 16).ok()).flatten()
    };
    let (v, p) = match (field("VID_"), field("PID_")) {
        (Some(v), Some(p)) => (v, p),
        _ => (field("VEN_")?, field("DEV_")?),
    };
    Some(format!("{v:04x}:{p:04x}"))
}

/// REG_MULTI_SZ / DEVPROP_TYPE_STRING_LIST: NUL separated, double NUL terminated
pub fn parse_multi_sz(buf: &[u16]) -> Vec<String> {
    buf.split(|&c| c == 0)
        .filter(|s| !s.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}

/// UTF-16 string up to the first NUL
pub fn parse_sz(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// FILETIME (100 ns ticks since 1601-01-01 UTC) -> "YYYY-MM-DD"
pub fn filetime_to_date(ticks: u64) -> Option<String> {
    const TICKS_PER_DAY: u64 = 864_000_000_000;
    // Days from 1601-01-01 to 1970-01-01
    const EPOCH_DAYS: i64 = 134_774;
    if ticks == 0 {
        return None;
    }
    let days = (ticks / TICKS_PER_DAY) as i64 - EPOCH_DAYS;
    let (y, m, d) = civil_from_days(days);
    Some(format!("{y:04}-{m:02}-{d:02}"))
}

/// Howard Hinnant's algorithm: days since 1970-01-01 -> (year, month, day)
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// GUID bytes as stored by DEVPROP_TYPE_GUID -> "{8c7ed206-3f8a-4827-b3ab-ae9e1faefc6c}"
pub fn guid_string(b: &[u8; 16]) -> String {
    let d1 = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let d2 = u16::from_le_bytes([b[4], b[5]]);
    let d3 = u16::from_le_bytes([b[6], b[7]]);
    format!(
        "{{{d1:08x}-{d2:04x}-{d3:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}}}",
        b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str, parent: Option<&str>, loc: Option<&str>) -> DevNode {
        DevNode {
            instance_id: id.into(),
            parent: parent.map(Into::into),
            location_paths: loc.map(|l| vec![l.to_owned()]).unwrap_or_default(),
            ..Default::default()
        }
    }

    /// Root hub -> dock hub on PRT2 -> NIC + composite audio with one interface
    fn sample() -> DeviceTree {
        DeviceTree::new(vec![
            // Interface listed before its parent: inheritance must not depend on order
            node(r"USB\VID_0D8C&PID_0014&MI_00\8&1", Some(r"USB\VID_0D8C&PID_0014\7&3"), None),
            node(r"USB\ROOT_HUB30\5&1", Some(r"PCI\VEN_1022&DEV_1128\4&1"), None),
            node(
                r"USB\VID_2109&PID_0817\6&1",
                Some(r"USB\ROOT_HUB30\5&1"),
                Some("ACPI(_SB_)#ACPI(PCI0)#ACPI(GP17)#ACPI(XHC1)#ACPI(RHUB)#ACPI(PRT2)"),
            ),
            node(
                r"USB\VID_0BDA&PID_8156\7&2",
                Some(r"USB\VID_2109&PID_0817\6&1"),
                Some("ACPI(_SB_)#ACPI(PCI0)#ACPI(GP17)#ACPI(XHC1)#ACPI(RHUB)#ACPI(PRT2)#USB(1)"),
            ),
            node(r"USB\VID_0D8C&PID_0014\7&3", Some(r"USB\VID_2109&PID_0817\6&1"), None),
        ])
    }

    #[test]
    fn root_ports_come_from_location_paths_and_are_inherited() {
        let t = sample();
        let port = |id: &str| t.get(id).unwrap().root_port.clone();
        assert_eq!(port(r"USB\VID_2109&PID_0817\6&1").as_deref(), Some("XHC1.PRT2"));
        assert_eq!(port(r"USB\VID_0BDA&PID_8156\7&2").as_deref(), Some("XHC1.PRT2"));
        assert_eq!(port(r"USB\VID_0D8C&PID_0014\7&3").as_deref(), Some("XHC1.PRT2"));
        assert_eq!(port(r"USB\VID_0D8C&PID_0014&MI_00\8&1").as_deref(), Some("XHC1.PRT2"));
        assert_eq!(port(r"USB\ROOT_HUB30\5&1"), None, "root hub is above the ports");
    }

    #[test]
    fn descendants_and_depth() {
        let t = sample();
        let ids: Vec<&str> = t
            .descendants(r"USB\VID_2109&PID_0817\6&1")
            .iter()
            .map(|n| n.instance_id.as_str())
            .collect();
        assert_eq!(
            ids,
            [r"USB\VID_0BDA&PID_8156\7&2", r"USB\VID_0D8C&PID_0014\7&3", r"USB\VID_0D8C&PID_0014&MI_00\8&1"]
        );
        assert_eq!(t.depth(r"USB\ROOT_HUB30\5&1"), 0, "parent PCI node is not in the tree");
        assert_eq!(t.depth(r"USB\VID_0D8C&PID_0014&MI_00\8&1"), 3);
    }

    #[test]
    fn details_for_slot_devices_but_not_for_paired_bluetooth_devices() {
        let mut nodes = sample().nodes;
        let mut radio = node(
            r"USB\VID_0E8D&PID_0717&MI_00\7&9",
            Some(r"USB\ROOT_HUB30\5&1"),
            Some("ACPI(_SB_)#ACPI(PCI0)#ACPI(GP17)#ACPI(XHC1)#ACPI(RHUB)#ACPI(PRT5)"),
        );
        radio.class = Some("Bluetooth".into());
        nodes.push(radio);
        nodes.push(node(r"BTHENUM\{0000110B}_HEADSET\8&1", Some(r"USB\VID_0E8D&PID_0717&MI_00\7&9"), None));
        nodes.push(node(r"USB4\ROOT_DEVICE_ROUTER&VID_1022&PID_1121\5&1", Some(r"PCI\VEN_1022&DEV_1121\4&1"), None));
        nodes.push(node(r"USB4\DOCK_ROUTER\6&1", Some(r"USB4\ROOT_DEVICE_ROUTER&VID_1022&PID_1121\5&1"), None));
        let mut nic = node(r"PCI\VEN_8086&DEV_15F2\4&2", Some(r"PCI\VEN_1022&DEV_1121\4&1"), None);
        nic.class = Some("Net".into());
        nodes.push(nic);
        nodes.push(node(r"ACPI\PNP0C0A\1", None, None));
        // Thunderbolt dock: PCIe switch below the laptop's root port, USB controller below it
        let mut root = node(r"PCI\VEN_1022&DEV_150A\3&1", None, None);
        root.in_local_machine = Some(true);
        let mut switch = node(r"PCI\VEN_8086&DEV_1578\U51C3", Some(r"PCI\VEN_1022&DEV_150A\3&1"), None);
        switch.in_local_machine = Some(false);
        let mut xhci = node(r"PCI\VEN_1B21&DEV_1142\8&3", Some(r"PCI\VEN_8086&DEV_1578\U51C3"), None);
        xhci.in_local_machine = Some(false);
        nodes.extend([root, switch, xhci]);
        nodes.push(node(r"USB\VID_0BDA&PID_8153\0002", Some(r"PCI\VEN_1B21&DEV_1142\8&3"), None));
        let t = DeviceTree::new(nodes);
        let wanted: Vec<(&str, bool)> =
            t.nodes.iter().zip(t.wants_details()).map(|(n, w)| (n.instance_id.as_str(), w)).collect();
        let get = |id: &str| wanted.iter().find(|(i, _)| *i == id).unwrap().1;
        assert!(get(r"USB\VID_0BDA&PID_8156\7&2"), "device on a root port");
        assert!(get(r"USB\VID_0D8C&PID_0014&MI_00\8&1"), "interface inherits the port");
        assert!(!get(r"USB\ROOT_HUB30\5&1"), "root hub is not on a port");
        assert!(get(r"USB\VID_0E8D&PID_0717&MI_00\7&9"), "the radio itself sits on a port");
        assert!(!get(r"BTHENUM\{0000110B}_HEADSET\8&1"), "paired headset is wireless");
        assert!(get(r"USB4\ROOT_DEVICE_ROUTER&VID_1022&PID_1121\5&1"));
        assert!(get(r"USB4\DOCK_ROUTER\6&1"), "below the USB4 router");
        assert!(get(r"PCI\VEN_8086&DEV_15F2\4&2"), "network adapter");
        assert!(!get(r"ACPI\PNP0C0A\1"), "unrelated system device");
        assert!(!get(r"PCI\VEN_1022&DEV_150A\3&1"), "laptop's own PCIe root port");
        assert!(t.is_tunnel_top(t.get(r"PCI\VEN_8086&DEV_1578\U51C3").unwrap()));
        assert!(!t.is_tunnel_top(t.get(r"PCI\VEN_1B21&DEV_1142\8&3").unwrap()), "below the top");
        assert!(get(r"PCI\VEN_8086&DEV_1578\U51C3"), "tunneled PCIe switch");
        assert!(get(r"USB\VID_0BDA&PID_8153\0002"), "NIC behind the tunneled USB controller");
    }

    #[test]
    fn descendants_survive_a_cycle() {
        let t = DeviceTree::new(vec![node("A", Some("B"), None), node("B", Some("A"), None)]);
        assert!(t.descendants("A").len() <= 2);
        assert!(t.depth("A") <= 3);
    }

    #[test]
    fn hardware_ids_from_instance_ids() {
        assert_eq!(hw_id(r"USB\VID_0BDA&PID_8153\000001").as_deref(), Some("0bda:8153"));
        assert_eq!(hw_id(r"USB\VID_32ac&PID_001C&MI_02\7&20AE").as_deref(), Some("32ac:001c"));
        assert_eq!(
            hw_id(r"USB4\ROOT_DEVICE_ROUTER&VID_1022&PID_1121\5&134596&0&0").as_deref(),
            Some("1022:1121")
        );
        assert_eq!(hw_id(r"PCI\VEN_8086&DEV_15F2&SUBSYS_00008086\4&1").as_deref(), Some("8086:15f2"));
        assert_eq!(hw_id(r"USB\ROOT_HUB30\5&31933672&0&0"), None);
        assert_eq!(hw_id(r"USB\VID_12\x"), None, "too short");
    }

    #[test]
    fn utf16_strings() {
        let w = |s: &str| s.encode_utf16().collect::<Vec<_>>();
        let mut multi = w("USB\\VID_1\0USB\\Class_09\0\0");
        assert_eq!(parse_multi_sz(&multi), ["USB\\VID_1", "USB\\Class_09"]);
        multi.clear();
        assert!(parse_multi_sz(&multi).is_empty());
        assert_eq!(parse_sz(&w("Realtek\0junk")), "Realtek");
        assert_eq!(parse_sz(&w("no nul")), "no nul");
    }

    #[test]
    fn filetime_dates() {
        // 1970-01-01 = 116444736000000000 ticks
        assert_eq!(filetime_to_date(116_444_736_000_000_000).as_deref(), Some("1970-01-01"));
        // Inbox drivers are dated 2006-06-21
        assert_eq!(filetime_to_date(127_953_216_000_000_000).as_deref(), Some("2006-06-21"));
        // Leap day 2024-02-29 12:00
        assert_eq!(filetime_to_date(133_536_816_000_000_000).as_deref(), Some("2024-02-29"));
        assert_eq!(filetime_to_date(0), None);
    }

    #[test]
    fn guid_formatting() {
        // {8c7ed206-3f8a-4827-b3ab-ae9e1faefc6c} as stored in memory
        let b = [
            0x06, 0xd2, 0x7e, 0x8c, 0x8a, 0x3f, 0x27, 0x48, 0xb3, 0xab, 0xae, 0x9e, 0x1f, 0xae, 0xfc, 0x6c,
        ];
        assert_eq!(guid_string(&b), "{8c7ed206-3f8a-4827-b3ab-ae9e1faefc6c}");
    }

    #[test]
    fn inbox_driver() {
        let d = DriverInfo { provider: Some("Microsoft".into()), ..Default::default() };
        assert!(d.is_inbox());
        assert!(DriverInfo::default().is_empty());
    }
}
