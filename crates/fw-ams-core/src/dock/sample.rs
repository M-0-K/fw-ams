//! Anonymised dock modelled on a Dell TB16 on a FW13 AI 300: test fixture and `--mock` data.

use super::devtree::{DevNode, DeviceTree, DriverInfo};
use super::model::*;
use super::report::DockInput;
use crate::model::UsbSpeed;

pub(crate) fn node(id: &str, parent: Option<&str>) -> DevNode {
    DevNode {
        instance_id: id.into(),
        parent: parent.map(Into::into),
        started: true,
        ..Default::default()
    }
}

pub(crate) fn with(mut n: DevNode, f: impl FnOnce(&mut DevNode)) -> DevNode {
    f(&mut n);
    n
}

pub(crate) const GPU: &str = r"PCI\VEN_1002&DEV_150E\4&1";
pub(crate) const PCIE_ROOT: &str = r"PCI\VEN_1022&DEV_150A\3&1";
pub(crate) const ROOT_ROUTER: &str = r"USB4\ROOT_DEVICE_ROUTER&VID_1022&PID_1120\5&1&0&0";
pub(crate) const CABLE: &str = r"USB4\VID_8086&PID_1578\6&1&0&2";
pub(crate) const DOCK: &str = r"USB4\VID_8086&PID_1578\7&1&1&3";
pub(crate) const TUNNEL: &str = r"PCI\VEN_8086&DEV_15D3\8&1";
pub(crate) const XHCI: &str = r"PCI\VEN_1B21&DEV_1142\9&1";
pub(crate) const ROOT_HUB: &str = r"USB\ASMEDIAROOT_HUB\9&2&1&0";
pub(crate) const HUB: &str = r"USB\VID_0424&PID_5807\00000810";
pub(crate) const NIC: &str = r"USB\VID_0BDA&PID_8153\000001";
pub(crate) const KEYBOARD: &str = r"USB\VID_046D&PID_C52B\5&3&0&4";
pub(crate) const KEYBOARD_HID: &str = r"HID\VID_046D&PID_C52B&MI_00\7&4&0&0";
pub(crate) const MONITOR: &str = r"DISPLAY\DELA0E7\5&1&0&UID279";
pub(crate) const MONITOR_4K: &str = r"DISPLAY\SAM0F2B\5&1&0&UID280";
pub(crate) const DOCK_BOX: &str = "{00000000-0000-0000-0000-00aaaaaaaaaa}";
pub(crate) const KEYBOARD_BOX: &str = "{11111111-1111-1111-1111-111111111111}";
pub(crate) const NET_GUID: &str = "{22222222-2222-2222-2222-222222222222}";

fn local(n: DevNode) -> DevNode {
    with(n, |n| n.in_local_machine = Some(true))
}

fn external(n: DevNode, container: &str) -> DevNode {
    with(n, |n| {
        n.in_local_machine = Some(false);
        n.container_id = Some(container.into());
    })
}

fn tb16_tree() -> DeviceTree {
    DeviceTree::new(vec![
        local(with(node(GPU, None), |n| n.class = Some("Display".into()))),
        local(node(PCIE_ROOT, None)),
        local(with(node(ROOT_ROUTER, None), |n| n.name = Some("USB4-Stammrouter (1.0)".into()))),
        local(with(node(CABLE, Some(ROOT_ROUTER)), |n| {
            n.name = Some("Thunderbolt 3(TM)-Router, Dell – Dell Thunderbolt Cable".into());
        })),
        local(with(node(DOCK, Some(CABLE)), |n| {
            n.name = Some("Thunderbolt 3(TM)-Router, Dell – Dell Thunderbolt Dock".into());
            n.hardware_ids = vec![r"USB4\VID_8086&PID_1578&REV_0004".into()];
        })),
        external(node(TUNNEL, Some(PCIE_ROOT)), DOCK_BOX),
        external(node(XHCI, Some(TUNNEL)), DOCK_BOX),
        external(with(node(ROOT_HUB, Some(XHCI)), |n| n.name = Some("ASMedia USB Root Hub".into())), DOCK_BOX),
        external(
            with(node(HUB, Some(ROOT_HUB)), |n| {
                n.name = Some("Generic SuperSpeed USB Hub".into());
                n.class = Some("USB".into());
                n.hardware_ids = vec![r"USB\ASMEDIAUSBD_HubSS&VID_0424&PID_5807&REV_0204".into()];
            }),
            DOCK_BOX,
        ),
        external(
            with(node(NIC, Some(HUB)), |n| {
                n.name = Some("Realtek USB GbE Family Controller".into());
                n.class = Some("Net".into());
                n.net_guid = Some(NET_GUID.into());
                n.driver = Some(DriverInfo { provider: Some("Realtek".into()), ..Default::default() });
            }),
            DOCK_BOX,
        ),
        external(
            with(node(KEYBOARD, Some(HUB)), |n| {
                n.bus_name = Some("USB Receiver".into());
                n.class = Some("USB".into());
            }),
            KEYBOARD_BOX,
        ),
        external(with(node(KEYBOARD_HID, Some(KEYBOARD)), |n| n.class = Some("Keyboard".into())), KEYBOARD_BOX),
        with(node(MONITOR, Some(GPU)), |n| {
            n.class = Some("Monitor".into());
            n.name = Some("Generic Monitor (Dell S2417DG)".into());
        }),
        with(node(MONITOR_4K, Some(GPU)), |n| {
            n.class = Some("Monitor".into());
            n.name = Some("Generic PnP Monitor".into());
        }),
    ])
}

pub fn input() -> DockInput {
    DockInput {
        tree: tb16_tree(),
        monitors: vec![
            RawMonitor { output: MonitorOutput::Internal, ..Default::default() },
            RawMonitor {
                instance_id: Some(MONITOR.into()),
                name: Some("DELL S2417DG".into()),
                output: MonitorOutput::DisplayPortTunnel,
                width: Some(2560),
                height: Some(1440),
                refresh_hz: Some(144.0),
            },
            RawMonitor {
                instance_id: Some(MONITOR_4K.into()),
                name: Some("LU28R55".into()),
                output: MonitorOutput::DisplayPortTunnel,
                width: Some(3840),
                height: Some(2160),
                refresh_hz: Some(60.0),
            },
        ],
        adapters: vec![RawNetAdapter {
            guid: NET_GUID.into(),
            name: Some("Ethernet 3".into()),
            mac: Some("AA-BB-CC-DD-EE-FF".into()),
            up: true,
            speed_bps: Some(100_000_000),
            ipv4: vec!["192.168.1.20".into()],
            ..Default::default()
        }],
        usb_links: vec![UsbLink { instance_id: KEYBOARD.into(), speed: UsbSpeed::Full, usb_version: "2.00".into() }],
    }
}

