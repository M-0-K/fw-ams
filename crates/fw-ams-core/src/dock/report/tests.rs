//! Dock detection on the anonymised TB16 sample and small hand-made trees.

use super::*;
use crate::dock::sample::{self, *};
use crate::cards::slots;
use crate::mock;

fn build_mock(input: &DockInput) -> DockReport {
    let s = mock::snapshot();
    fw_ams_i18n::with_lang(fw_ams_i18n::Lang::En, || build(input, &s, &slots::layout(s.system.model)))
}

#[test]
fn finds_the_thunderbolt_dock_behind_its_cable() {
    let r = build_mock(&sample::input());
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
    let r = build_mock(&sample::input());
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

    assert_eq!(d.monitors.len(), 2);
    let m = &d.monitors[0];
    assert_eq!((m.name.as_str(), m.manufacturer.as_deref(), m.likely), ("DELL S2417DG", Some("Dell"), false));
    assert_eq!((d.monitors[1].name.as_str(), d.monitors[1].manufacturer.as_deref()), ("LU28R55", Some("Samsung")));
    assert!(r.other_monitors.is_empty());
    // Router, cable, PCIe tunnel and everything below in the driver list
    assert!(d.drivers.iter().any(|x| x.instance_id == XHCI));
    assert!(d.drivers.iter().any(|x| x.instance_id == CABLE));
}

#[test]
fn no_dock_without_routers_or_hubs() {
    let mut input = sample::input();
    input.tree = DeviceTree::new(input.tree.nodes.into_iter().filter(|n| n.instance_id == GPU || n.instance_id == MONITOR).collect());
    let r = build_mock(&input);
    assert!(r.docks.is_empty());
    assert_eq!(r.other_monitors.len(), 2, "monitors stay visible without a dock");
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
    let mut input = sample::input();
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
    let r = masked(&build_mock(&sample::input()));
    let n = &r.docks[0].network[0];
    assert_eq!(n.mac.as_deref(), Some("AA-BB-CC-XX-XX-XX"));
    assert_eq!(n.ipv4, vec!["x.x.x.x"]);
    assert!(r.docks[0].drivers.iter().all(|x| x.instance_id.ends_with('…')));
}
