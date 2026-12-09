//! Anonymised device trees modelled on real docks (Dell TB16 on a FW13 AI 300).

use super::*;
use crate::dock::DriverInfo;
use crate::cards::slots;
use crate::mock;

fn node(id: &str, parent: Option<&str>) -> DevNode {
    DevNode {
        instance_id: id.into(),
        parent: parent.map(Into::into),
        started: true,
        ..Default::default()
    }
}

fn with(mut n: DevNode, f: impl FnOnce(&mut DevNode)) -> DevNode {
    f(&mut n);
    n
}

const GPU: &str = r"PCI\VEN_1002&DEV_150E\4&1";
const PCIE_ROOT: &str = r"PCI\VEN_1022&DEV_150A\3&1";
const ROOT_ROUTER: &str = r"USB4\ROOT_DEVICE_ROUTER&VID_1022&PID_1120\5&1&0&0";
const CABLE: &str = r"USB4\VID_8086&PID_1578\6&1&0&2";
const DOCK: &str = r"USB4\VID_8086&PID_1578\7&1&1&3";
const TUNNEL: &str = r"PCI\VEN_8086&DEV_15D3\8&1";
const XHCI: &str = r"PCI\VEN_1B21&DEV_1142\9&1";
const ROOT_HUB: &str = r"USB\ASMEDIAROOT_HUB\9&2&1&0";
const HUB: &str = r"USB\VID_0424&PID_5807\00000810";
const NIC: &str = r"USB\VID_0BDA&PID_8153\000001";
const KEYBOARD: &str = r"USB\VID_046D&PID_C52B\5&3&0&4";
const KEYBOARD_HID: &str = r"HID\VID_046D&PID_C52B&MI_00\7&4&0&0";
const MONITOR: &str = r"DISPLAY\DELA0E7\5&1&0&UID279";
const DOCK_BOX: &str = "{00000000-0000-0000-0000-00aaaaaaaaaa}";
const KEYBOARD_BOX: &str = "{11111111-1111-1111-1111-111111111111}";
const NET_GUID: &str = "{22222222-2222-2222-2222-222222222222}";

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
    ])
}

fn tb16_input() -> DockInput {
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

fn build_mock(input: &DockInput) -> DockReport {
    let s = mock::snapshot();
    fw_ams_i18n::with_lang(fw_ams_i18n::Lang::En, || build(input, &s, &slots::layout(s.system.model)))
}

#[test]
fn finds_the_thunderbolt_dock_behind_its_cable() {
    let r = build_mock(&tb16_input());
    assert_eq!(r.docks.len(), 1, "{:#?}", r.docks);
    let d = &r.docks[0];
    assert_eq!(d.name, "Dell Thunderbolt Dock");
    assert_eq!(d.vendor.as_deref(), Some("Dell"));
    assert_eq!(d.kind, DockKind::Thunderbolt);
    assert_eq!(d.firmware.as_deref(), Some("0.04"));
    // Mock: the only USB-C port with a partner is the charger on PD port 3 (left back)
    assert_eq!(d.pd_port, Some(3));
    assert!(d.slot_guessed);
    assert!(d.power.as_ref().unwrap().charges_laptop);
}

#[test]
fn groups_devices_and_ties_network_and_monitor() {
    let r = build_mock(&tb16_input());
    let d = &r.docks[0];
    let names: Vec<(&str, bool)> = d.devices.iter().map(|x| (x.name.as_str(), x.built_in)).collect();
    assert!(names.contains(&("Generic SuperSpeed USB Hub", true)), "{names:?}");
    assert!(names.contains(&("Realtek USB GbE Family Controller", true)), "{names:?}");
    assert!(names.contains(&("USB Receiver", false)), "{names:?}");
    let receiver = d.devices.iter().find(|x| x.name == "USB Receiver").unwrap();
    assert_eq!(receiver.kind, "Keyboard");
    assert_eq!(receiver.speed, Some(UsbSpeed::Full));

    assert_eq!(d.network.len(), 1);
    let n = &d.network[0];
    assert_eq!((n.connection.as_deref(), n.speed_mbps, n.up), (Some("Ethernet 3"), Some(100), true));
    assert!(d.hints.iter().any(|h| h.message.contains("100 Mbit/s")), "{:?}", d.hints);

    assert_eq!(d.monitors.len(), 1);
    let m = &d.monitors[0];
    assert_eq!((m.name.as_str(), m.manufacturer.as_deref(), m.likely), ("DELL S2417DG", Some("Dell"), false));
    assert!(r.other_monitors.is_empty());
    // Router, cable, PCIe tunnel and everything below in the driver list
    assert!(d.drivers.iter().any(|x| x.instance_id == XHCI));
    assert!(d.drivers.iter().any(|x| x.instance_id == CABLE));
}

#[test]
fn no_dock_without_routers_or_hubs() {
    let mut input = tb16_input();
    input.tree = DeviceTree::new(input.tree.nodes.into_iter().filter(|n| n.instance_id == GPU || n.instance_id == MONITOR).collect());
    let r = build_mock(&input);
    assert!(r.docks.is_empty());
    assert_eq!(r.other_monitors.len(), 1, "monitor stays visible without a dock");
}

#[test]
fn usb_c_dock_on_a_calibrated_root_port() {
    // Right front is calibrated as XHC0.PRT2 on the AI 300; a hub there with a NIC is a USB-C dock
    let tree = DeviceTree::new(vec![
        with(node(r"USB\VID_2109&PID_2817\1", None), |n| {
            n.root_port = Some("XHC0.PRT2".into());
            n.container_id = Some(DOCK_BOX.into());
            n.hardware_ids = vec![r"USB\VID_2109&PID_2817&REV_0473".into()];
            n.name = Some("Generic USB Hub".into());
        }),
        with(node(r"USB\VID_0BDA&PID_8153\2", Some(r"USB\VID_2109&PID_2817\1")), |n| {
            n.class = Some("Net".into());
            n.container_id = Some(DOCK_BOX.into());
        }),
    ]);
    let r = build_mock(&DockInput { tree, ..Default::default() });
    assert_eq!(r.docks.len(), 1);
    let d = &r.docks[0];
    assert_eq!((d.kind, d.slot, d.slot_guessed), (DockKind::UsbC, Some(4), false));
    assert_eq!(d.name, "USB-C dock (VIA Labs)");
    assert_eq!(d.firmware.as_deref(), Some("4.73"));
}

#[test]
fn reports_driver_problems() {
    let mut input = tb16_input();
    input.tree.nodes.iter_mut().find(|n| n.instance_id == NIC).unwrap().problem = Some(28);
    let r = build_mock(&input);
    assert!(r.docks[0].hints.iter().any(|h| h.severity == Severity::Warning && h.message.contains("code 28")));
}

#[test]
fn monitor_device_path_to_instance_id() {
    assert_eq!(
        monitor_instance_id(r"\\?\DISPLAY#DELA0E7#5&e869f29&0&UID279#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}").as_deref(),
        Some(r"DISPLAY\DELA0E7\5&e869f29&0&UID279")
    );
    assert_eq!(monitor_instance_id("garbage"), None);
}

#[test]
fn masking_hides_mac_ip_and_serials() {
    let r = masked(&build_mock(&tb16_input()));
    let n = &r.docks[0].network[0];
    assert_eq!(n.mac.as_deref(), Some("AA-BB-CC-XX-XX-XX"));
    assert_eq!(n.ipv4, vec!["x.x.x.x"]);
    assert!(r.docks[0].drivers.iter().all(|x| x.instance_id.ends_with('…')));
}
