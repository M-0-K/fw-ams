//! Dock detection: which devices, displays and network adapters belong to which dock, and
//! behind which slot it hangs. Platform independent, works on [`DockInput`].
//!
//! - Thunderbolt/USB4 docks: device routers below a host USB4 router; their PCIe tunnel (dock
//!   USB controller, NIC, ...) is assigned when there is exactly one such dock.
//! - USB-C docks and hubs: a USB hub behind a calibrated root port of a slot.
//! - Slot of a Thunderbolt dock: from the PD state when exactly one USB-C port has a partner
//!   that powers the laptop or drives a display.
//! - Monitors: DisplayLink monitors belong to their dock for sure; DisplayPort/HDMI monitors
//!   only by elimination (one display capable dock, no display expansion card active).

use super::devtree::{is_usb4_router, DevNode, DeviceTree};
use super::model::*;
use crate::cards::slots::SlotDef;
use crate::model::{CardKind, Hint, Partner, PowerRole, Severity, Snapshot, UsbSpeed};
use fw_ams_i18n::tr;
use std::collections::HashSet;

/// Container id Windows gives to nodes without a physical device of their own
const NULL_CONTAINER: &str = "{00000000-0000-0000-ffff-ffffffffffff}";
const DISPLAYLINK_VID: &str = "17e9";

/// Raw OS data the report is built from
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockInput {
    pub tree: DeviceTree,
    pub monitors: Vec<RawMonitor>,
    pub adapters: Vec<RawNetAdapter>,
    pub usb_links: Vec<UsbLink>,
}

pub fn build(input: &DockInput, snapshot: &Snapshot, layout: &[SlotDef]) -> DockReport {
    let tree = &input.tree;
    let mut docks: Vec<(Dock, Vec<&DevNode>)> = vec![];

    // Thunderbolt / USB4 docks
    let tunnel: Vec<&DevNode> = tree
        .nodes
        .iter()
        .filter(|n| tree.is_tunnel_top(n))
        .flat_map(|t| std::iter::once(t).chain(tree.descendants(&t.instance_id)))
        .collect();
    let host_routers: Vec<&DevNode> = tree.nodes.iter().filter(|n| is_usb4_router(n)).collect();
    let tb: Vec<(&DevNode, Vec<&DevNode>)> = host_routers
        .iter()
        .map(|h| {
            let routers: Vec<&DevNode> =
                tree.descendants(&h.instance_id).into_iter().filter(|n| is_device_router(n)).collect();
            (*h, routers)
        })
        .filter(|(_, r)| !r.is_empty())
        .collect();
    let tb_count = tb.len();
    for (_, routers) in tb {
        // The deepest router is the dock; active cables have a router of their own
        let main = routers
            .iter()
            .rev()
            .find(|r| !r.name.as_deref().unwrap_or("").to_ascii_lowercase().contains("cable"))
            .unwrap_or(routers.last().unwrap());
        // Routers further down are descendants of the first one already
        let mut nodes: Vec<&DevNode> = vec![routers[0]];
        nodes.extend(tree.descendants(&routers[0].instance_id));
        for r in &routers[1..] {
            if !nodes.iter().any(|n| n.instance_id == r.instance_id) {
                nodes.push(r);
                nodes.extend(tree.descendants(&r.instance_id));
            }
        }
        if tb_count == 1 {
            nodes.extend(tunnel.iter().copied());
        }
        let usb4 = !main.name.as_deref().is_some_and(|n| n.contains("Thunderbolt"));
        let (name, vendor) = router_name(main);
        let dock = Dock {
            id: main.instance_id.clone(),
            name,
            vendor,
            kind: if usb4 { DockKind::Usb4 } else { DockKind::Thunderbolt },
            slot: None,
            slot_label: None,
            slot_guessed: false,
            pd_port: None,
            firmware: revision(main),
            power: None,
            monitors: vec![],
            network: vec![],
            devices: vec![],
            drivers: vec![],
            hints: vec![],
        };
        docks.push((dock, nodes));
    }

    // USB-C docks and hubs: topmost external hubs on a root port, grouped by physical device
    let tunnel_ids: HashSet<String> = tunnel.iter().map(|n| n.instance_id.to_ascii_uppercase()).collect();
    let top_hubs: Vec<&DevNode> = tree
        .nodes
        .iter()
        .filter(|n| {
            is_external_hub(n)
                && n.root_port.is_some()
                && !tunnel_ids.contains(&n.instance_id.to_ascii_uppercase())
                && !n.parent.as_deref().and_then(|p| tree.get(p)).is_some_and(is_external_hub)
        })
        .collect();
    let mut groups: Vec<Vec<&DevNode>> = vec![];
    for h in top_hubs {
        let key = container(h);
        match groups.iter_mut().find(|g| key.is_some() && container(g[0]) == key) {
            Some(g) => g.push(h),
            None => groups.push(vec![h]),
        }
    }
    for hubs in groups {
        let mut nodes: Vec<&DevNode> = vec![];
        for h in &hubs {
            nodes.push(h);
            nodes.extend(tree.descendants(&h.instance_id));
        }
        let def = layout.iter().find(|d| {
            hubs.iter().any(|h| {
                h.root_port.as_deref().is_some_and(|rp| d.usb_ports.iter().any(|p| p.eq_ignore_ascii_case(rp)))
            })
        });
        let displaylink = nodes.iter().any(|n| n.hw_id.as_deref().is_some_and(|h| h.starts_with(DISPLAYLINK_VID)));
        let has_net = nodes.iter().any(|n| is_class(n, "Net"));
        let port = def.and_then(|d| d.pd_port).and_then(|i| snapshot.ports.iter().find(|p| p.index == i));
        let kind = if displaylink {
            DockKind::DisplayLink
        } else if has_net || port.is_some_and(|p| p.dp_alt_mode) {
            DockKind::UsbC
        } else {
            DockKind::Hub
        };
        let main = hubs[0];
        let vendor = vendor_name(main);
        let name = match kind {
            DockKind::Hub => tr!("USB-Hub", "USB hub"),
            DockKind::DisplayLink => tr!("DisplayLink-Dock", "DisplayLink dock"),
            _ => tr!("USB-C-Dock", "USB-C dock"),
        };
        let label = def.and_then(|d| snapshot.slots.iter().find(|s| s.number == d.number)).map(|s| s.location.label.clone());
        let dock = Dock {
            id: main.instance_id.clone(),
            name: match &vendor {
                Some(v) => format!("{name} ({v})"),
                None => name,
            },
            vendor,
            kind,
            slot: def.map(|d| d.number),
            slot_label: label,
            slot_guessed: false,
            pd_port: def.and_then(|d| d.pd_port),
            firmware: revision(main),
            power: None,
            monitors: vec![],
            network: vec![],
            devices: vec![],
            drivers: vec![],
            hints: vec![],
        };
        docks.push((dock, nodes));
    }

    guess_slots(&mut docks, snapshot);
    for (dock, nodes) in &mut docks {
        fill(dock, nodes, tree, input, snapshot);
    }
    let mut docks: Vec<Dock> = docks.into_iter().map(|(d, _)| d).collect();
    let other_monitors = assign_monitors(&mut docks, input, tree, snapshot);
    for d in &mut docks {
        d.hints.extend(hints(d));
    }
    DockReport { docks, other_monitors, supported: cfg!(windows), read_ms: 0 }
}

fn is_class(n: &DevNode, class: &str) -> bool {
    n.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(class))
}

/// USB4 router of an attached device (dock, cable, ...), not the host's own
fn is_device_router(n: &DevNode) -> bool {
    let id = n.instance_id.to_ascii_uppercase();
    id.starts_with(r"USB4\VID_")
}

/// A real USB hub (not a root hub of a controller)
fn is_external_hub(n: &DevNode) -> bool {
    let id = n.instance_id.to_ascii_uppercase();
    id.starts_with(r"USB\")
        && !id.contains("ROOT_HUB")
        && n.hardware_ids.iter().chain(n.name.iter()).any(|h| h.to_ascii_uppercase().contains("HUB"))
}

/// "Thunderbolt 3(TM)-Router, Dell – Dell Thunderbolt Dock" -> ("Dell Thunderbolt Dock", "Dell")
fn router_name(n: &DevNode) -> (String, Option<String>) {
    let full = n.name.clone().unwrap_or_else(|| n.instance_id.clone());
    let (head, product) = match full.rsplit_once(['–', '-']).filter(|(_, p)| !p.trim().is_empty()) {
        Some((h, p)) => (h, p.trim().to_owned()),
        None => ("", full.clone()),
    };
    let vendor = head.rsplit_once(',').map(|(_, v)| v.trim().to_owned()).filter(|v| !v.is_empty());
    (product, vendor.or_else(|| vendor_name(n)))
}

/// "REV_0204" of the first hardware id -> "2.04"
fn revision(n: &DevNode) -> Option<String> {
    n.hardware_ids.iter().find_map(|h| {
        let upper = h.to_ascii_uppercase();
        let start = upper.find("REV_")? + 4;
        let hex = upper.get(start..start + 4)?;
        let v = u16::from_str_radix(hex, 16).ok()?;
        Some(format!("{:x}.{:02x}", v >> 8, v & 0xff))
    })
}

fn vendor_name(n: &DevNode) -> Option<String> {
    let vid = n.hw_id.as_deref()?.split(':').next()?;
    let name = match vid {
        "0bda" => "Realtek",
        "2109" => "VIA Labs",
        "05e3" => "Genesys Logic",
        "0424" => "Microchip",
        "1a40" => "Terminus",
        "17e9" => "DisplayLink",
        "413c" => "Dell",
        "17ef" => "Lenovo",
        "03f0" => "HP",
        "2188" => "CalDigit",
        "32ac" => "Framework",
        "0b95" => "ASIX",
        "8086" => "Intel",
        "1b21" => "ASMedia",
        "2537" => "Norelsys",
        "1d5c" => "Fresco Logic",
        "174c" => "ASMedia",
        "045b" => "Renesas",
        _ => return None,
    };
    Some(name.to_owned())
}

/// Docks without a calibrated root port (all Thunderbolt docks, USB docks on uncalibrated
/// slots): when exactly one dock and exactly one USB-C port with a partner are left, they
/// belong together. Ports with a card that is not plain USB-C are no candidates.
fn guess_slots(docks: &mut [(Dock, Vec<&DevNode>)], s: &Snapshot) {
    let claimed: HashSet<u8> = docks.iter().filter_map(|(d, _)| d.pd_port).collect();
    let candidates: Vec<&crate::model::PdPort> = s
        .ports
        .iter()
        .filter(|p| !claimed.contains(&p.index) && p.partner != Partner::Nothing)
        .filter(|p| {
            s.slots
                .iter()
                .find(|x| x.pd_port == Some(p.index))
                .is_none_or(|x| matches!(x.card.kind, CardKind::UsbC | CardKind::EmptyOrPassive | CardKind::Unknown))
        })
        .collect();
    let open: Vec<usize> = docks.iter().enumerate().filter(|(_, (d, _))| d.slot.is_none()).map(|(i, _)| i).collect();
    if open.len() == 1 && candidates.len() == 1 {
        let port = candidates[0];
        let slot = s.slots.iter().find(|x| x.pd_port == Some(port.index));
        let d = &mut docks[open[0]].0;
        d.pd_port = Some(port.index);
        d.slot = slot.map(|x| x.number);
        d.slot_label = Some(slot.map(|x| x.location.label.clone()).unwrap_or_else(|| port.location.label.clone()));
        d.slot_guessed = true;
        if d.kind == DockKind::Hub && port.dp_alt_mode {
            d.kind = DockKind::UsbC;
        }
    }
}

fn fill(dock: &mut Dock, nodes: &[&DevNode], tree: &DeviceTree, input: &DockInput, s: &Snapshot) {
    let top_depth = nodes.iter().map(|n| tree.depth(&n.instance_id)).min().unwrap_or(0);
    dock.drivers = nodes
        .iter()
        .map(|n| DockDriverRow {
            depth: (tree.depth(&n.instance_id) - top_depth) as u32,
            name: display_name(n),
            class: n.class.clone(),
            hw_id: n.hw_id.clone(),
            instance_id: n.instance_id.clone(),
            driver: n.driver.clone(),
            started: n.started,
            problem: n.problem,
        })
        .collect();

    dock.network = nodes
        .iter()
        .filter(|n| is_class(n, "Net"))
        .map(|n| {
            let a = n
                .net_guid
                .as_deref()
                .and_then(|g| input.adapters.iter().find(|a| a.guid.eq_ignore_ascii_case(g)));
            DockNetwork {
                name: display_name(n),
                connection: a.and_then(|a| a.name.clone()),
                hw_id: n.hw_id.clone(),
                up: a.is_some_and(|a| a.up),
                speed_mbps: a.filter(|a| a.up).and_then(|a| a.speed_bps).map(|b| b / 1_000_000),
                mac: a.and_then(|a| a.mac.clone()),
                ipv4: a.map(|a| a.ipv4.clone()).unwrap_or_default(),
                driver: n.driver.clone(),
            }
        })
        .collect();

    // Physical devices: every USB device (not its interfaces) with the functions below it
    let hub_containers: HashSet<String> = nodes
        .iter()
        .filter(|n| is_external_hub(n))
        .filter_map(|n| container(n))
        .collect();
    for n in nodes.iter().copied().filter(|n| is_usb_device(tree, n)) {
        let mut group = vec![n];
        functions(tree, n, &mut group);
        let function = group.iter().copied().max_by_key(|m| class_rank(m)).unwrap_or(n);
        // Mice with macro keys and keyboards with a pointer report both functions
        let both = ["keyboard", "mouse"].iter().all(|c| group.iter().any(|m| is_class(m, c)));
        let link = input.usb_links.iter().find(|l| l.instance_id.eq_ignore_ascii_case(&n.instance_id));
        dock.devices.push(DockDevice {
            name: n.bus_name.clone().unwrap_or_else(|| display_name(function)),
            kind: if both { tr!("Eingabegerät", "Input device") } else { kind_label(function) },
            hw_id: n.hw_id.clone(),
            built_in: is_external_hub(n) || container(n).is_some_and(|c| hub_containers.contains(&c)),
            speed: link.map(|l| l.speed),
            usb_version: link.map(|l| l.usb_version.clone()),
            driver: function.driver.clone(),
            problem: group.iter().find_map(|m| m.problem),
        });
    }

    if let Some(p) = dock.pd_port.and_then(|i| s.ports.iter().find(|p| p.index == i)) {
        if p.partner != Partner::Nothing {
            dock.power = Some(DockPower {
                charges_laptop: p.power_role == PowerRole::Sink,
                voltage_v: p.voltage_v,
                current_a: p.current_a,
                power_w: p.power_w,
                max_power_w: p.max_power_w,
                pd_contract: p.pd_contract,
                epr_active: p.epr_active,
                active_charger: p.active_charger,
            });
        }
    }
}

/// A USB device of its own: not an interface or software child of a composite device (same
/// hardware id as its parent), not a controller's root hub
fn is_usb_device(tree: &DeviceTree, n: &DevNode) -> bool {
    let id = n.instance_id.to_ascii_uppercase();
    let parent_hw = n.parent.as_deref().and_then(|p| tree.get(p)).and_then(|p| p.hw_id.as_deref());
    id.starts_with(r"USB\") && !id.contains("ROOT_HUB") && !(n.hw_id.is_some() && n.hw_id.as_deref() == parent_hw)
}

/// Nodes below `n` up to the next USB device: its interfaces and their functions
fn functions<'a>(tree: &'a DeviceTree, n: &DevNode, out: &mut Vec<&'a DevNode>) {
    for c in tree.children(&n.instance_id) {
        if is_usb_device(tree, c) || out.len() > 64 {
            continue;
        }
        out.push(c);
        functions(tree, c, out);
    }
}

fn container(n: &DevNode) -> Option<String> {
    n.container_id
        .as_deref()
        .filter(|c| !c.eq_ignore_ascii_case(NULL_CONTAINER))
        .map(|c| c.to_ascii_lowercase())
}

fn display_name(n: &DevNode) -> String {
    n.name.clone().or_else(|| n.bus_name.clone()).unwrap_or_else(|| n.instance_id.clone())
}

/// How telling a node's class is for the device it belongs to
fn class_rank(n: &DevNode) -> u8 {
    match n.class.as_deref().map(str::to_ascii_lowercase).as_deref() {
        Some("net") => 9,
        Some("media") | Some("diskdrive") | Some("image") | Some("camera") | Some("monitor") => 8,
        Some("keyboard") | Some("mouse") => 7,
        Some("bluetooth") | Some("display") | Some("smartcardreader") | Some("printer") => 6,
        Some("hidclass") => 5,
        Some("usbdevice") | Some("wpd") => 4,
        Some("usb") => 2,
        _ => 1,
    }
}

fn kind_label(n: &DevNode) -> String {
    if is_external_hub(n) {
        return tr!("USB-Hub", "USB hub");
    }
    match n.class.as_deref().map(str::to_ascii_lowercase).as_deref() {
        Some("net") => tr!("Netzwerk", "Network"),
        Some("media") | Some("audioendpoint") => tr!("Audio", "Audio"),
        Some("diskdrive") => tr!("Speicher", "Storage"),
        Some("image") | Some("camera") => tr!("Kamera", "Camera"),
        Some("keyboard") => tr!("Tastatur", "Keyboard"),
        Some("mouse") => tr!("Maus", "Mouse"),
        Some("hidclass") => tr!("Eingabegerät", "Input device"),
        Some("bluetooth") => tr!("Bluetooth", "Bluetooth"),
        Some("display") => tr!("Grafik", "Graphics"),
        Some("monitor") => tr!("Monitor", "Monitor"),
        Some("smartcardreader") => tr!("Kartenleser", "Card reader"),
        Some("printer") => tr!("Drucker", "Printer"),
        _ => tr!("USB-Gerät", "USB device"),
    }
}

/// Monitors to docks. Returns the external monitors no dock could claim.
fn assign_monitors(docks: &mut [Dock], input: &DockInput, tree: &DeviceTree, s: &Snapshot) -> Vec<DockMonitor> {
    let display_card = s.slots.iter().any(|x| {
        matches!(x.card.kind, CardKind::Hdmi | CardKind::DisplayPort)
            && x.pd_port.and_then(|i| s.ports.iter().find(|p| p.index == i)).is_some_and(|p| p.dp_alt_mode)
    });
    let display_docks: Vec<usize> = docks
        .iter()
        .enumerate()
        .filter(|(_, d)| match d.kind {
            DockKind::Thunderbolt | DockKind::Usb4 => true,
            DockKind::UsbC => d.pd_port.and_then(|i| s.ports.iter().find(|p| p.index == i)).is_some_and(|p| p.dp_alt_mode),
            _ => false,
        })
        .map(|(i, _)| i)
        .collect();
    let tb_docks: Vec<usize> = display_docks
        .iter()
        .copied()
        .filter(|&i| matches!(docks[i].kind, DockKind::Thunderbolt | DockKind::Usb4))
        .collect();
    let mut others = vec![];
    for m in &input.monitors {
        if m.output == MonitorOutput::Internal {
            continue;
        }
        let node = m.instance_id.as_deref().and_then(|id| tree.get(id));
        let mut dm = DockMonitor {
            name: m
                .name
                .clone()
                .or_else(|| node.map(display_name))
                .unwrap_or_else(|| tr!("Monitor", "Monitor")),
            manufacturer: m.instance_id.as_deref().and_then(edid_vendor),
            output: m.output,
            width: m.width,
            height: m.height,
            refresh_hz: m.refresh_hz,
            likely: false,
            driver: node.and_then(|n| n.driver.clone()),
        };
        // Indirect (DisplayLink): the monitor hangs below the dock's own device
        let owner = node.and_then(|n| {
            docks.iter().position(|d| {
                ancestors(tree, n).any(|a| d.drivers.iter().any(|r| a.eq_ignore_ascii_case(&r.instance_id)))
            })
        });
        let target = match (owner, m.output) {
            (Some(i), _) => Some(i),
            (None, MonitorOutput::DisplayPortTunnel) if tb_docks.len() == 1 => Some(tb_docks[0]),
            (None, MonitorOutput::Indirect | MonitorOutput::Wireless) => None,
            (None, _) if display_docks.len() == 1 && !display_card => {
                dm.likely = true;
                Some(display_docks[0])
            }
            _ => None,
        };
        match target {
            Some(i) => docks[i].monitors.push(dm),
            None => others.push(dm),
        }
    }
    others
}

fn ancestors<'a>(tree: &'a DeviceTree, n: &'a DevNode) -> impl Iterator<Item = &'a str> {
    let mut cur = n.parent.as_deref();
    let mut steps = 0;
    std::iter::from_fn(move || {
        steps += 1;
        if steps > 64 {
            return None;
        }
        let id = cur?;
        cur = tree.get(id).and_then(|p| p.parent.as_deref());
        Some(id)
    })
}

/// `DISPLAY\DELA0E7\...` -> "Dell" for well known EDID vendor codes
fn edid_vendor(instance_id: &str) -> Option<String> {
    let code = instance_id.split('\\').nth(1)?.get(..3)?.to_ascii_uppercase();
    let name = match code.as_str() {
        "DEL" => "Dell",
        "SAM" => "Samsung",
        "GSM" => "LG",
        "LGD" => "LG Display",
        "AUS" => "ASUS",
        "ACR" => "Acer",
        "BNQ" => "BenQ",
        "PHL" => "Philips",
        "HWP" | "HPN" => "HP",
        "LEN" => "Lenovo",
        "AOC" => "AOC",
        "VSC" => "ViewSonic",
        "NEC" => "NEC",
        "EIZ" | "ENC" => "EIZO",
        "IVM" => "iiyama",
        "MSI" => "MSI",
        "GBT" => "Gigabyte",
        "BOE" => "BOE",
        "SHP" => "Sharp",
        "APP" => "Apple",
        "HKC" => "HKC",
        _ => return None,
    };
    Some(name.to_owned())
}

fn hints(d: &Dock) -> Vec<Hint> {
    let mut out = vec![];
    let warn = |message: String| Hint { severity: Severity::Warning, message };
    let info = |message: String| Hint { severity: Severity::Info, message };
    for r in &d.drivers {
        if let Some(code) = r.problem {
            out.push(warn(match code {
                28 => tr!("„{}“: kein Treiber installiert (Code 28).", "\"{}\": no driver installed (code 28).", r.name),
                43 => tr!(
                    "„{}“: Gerät hat einen Fehler gemeldet (Code 43). Ab- und wieder anstecken.",
                    "\"{}\": device reported a fault (code 43). Unplug and plug in again.",
                    r.name
                ),
                c => tr!("„{}“: Geräteproblem (Code {}).", "\"{}\": device problem (code {}).", r.name, c),
            }));
        }
    }
    for n in &d.network {
        if let Some(mbps) = n.speed_mbps.filter(|&m| m < 1000) {
            out.push(warn(tr!(
                "Netzwerk läuft nur mit {} Mbit/s. Kabel (mind. Cat 5e) oder Gegenstelle prüfen.",
                "Network runs at only {} Mbit/s. Check the cable (Cat 5e or better) or the other end.",
                mbps
            )));
        }
    }
    for dev in &d.devices {
        let usb3 = dev.usb_version.as_deref().and_then(|v| v.split('.').next()?.parse::<u8>().ok()).is_some_and(|m| m >= 3);
        if usb3 && dev.speed == Some(UsbSpeed::High) && !dev.kind.eq_ignore_ascii_case(&tr!("USB-Hub", "USB hub")) {
            out.push(info(tr!(
                "„{}“ kann USB 3, läuft aber nur mit USB 2.0. Anderen Port oder anderes Kabel versuchen.",
                "\"{}\" supports USB 3 but runs at USB 2.0 only. Try another port or cable.",
                dev.name
            )));
        }
    }
    if let Some(p) = &d.power {
        if p.charges_laptop && p.max_power_w.is_some_and(|w| w < 60.0) {
            out.push(info(tr!(
                "Das Dock liefert höchstens {:.0} W – unter Last kann der Akku trotzdem leerer werden.",
                "The dock supplies at most {:.0} W – under load the battery may still drain.",
                p.max_power_w.unwrap_or_default()
            )));
        }
    }
    if let Some(p) = d.power.as_ref().filter(|p| !p.charges_laptop && p.power_w > 0.5) {
        out.push(info(tr!(
            "Das Dock lädt den Laptop nicht – der Laptop versorgt es mit {} W. Manche Docks laden nur Laptops ihres Herstellers.",
            "The dock does not charge the laptop – the laptop powers it with {} W. Some docks only charge laptops of their own brand.",
            decimal(p.power_w)
        )));
    }
    if matches!(d.kind, DockKind::Thunderbolt | DockKind::Usb4) && d.slot.is_none() {
        out.push(info(tr!(
            "Der Slot des Docks ist nicht eindeutig (mehrere oder keine passenden USB-C-Ports).",
            "The dock's slot is ambiguous (several or no matching USB-C ports)."
        )));
    }
    out
}

/// One decimal in the number format of the current language
fn decimal(v: f32) -> String {
    let s = format!("{v:.1}");
    match fw_ams_i18n::lang() {
        fw_ams_i18n::Lang::De => s.replace('.', ","),
        _ => s,
    }
}

/// `\\?\DISPLAY#DELA0E7#5&e869f29&0&UID279#{e6f07b5f-...}` -> `DISPLAY\DELA0E7\5&e869f29&0&UID279`
pub fn monitor_instance_id(device_path: &str) -> Option<String> {
    let rest = device_path.strip_prefix(r"\\?\")?;
    let mut parts: Vec<&str> = rest.split('#').collect();
    if parts.len() < 4 || !parts.last()?.starts_with('{') {
        return None;
    }
    parts.pop();
    Some(parts.join("\\"))
}

/// Masks MAC addresses and serial-like instance id tails for sharing a report
pub fn masked(report: &DockReport) -> DockReport {
    let mut r = report.clone();
    let mask_id = |id: &mut String| {
        if let Some((head, _)) = id.rsplit_once('\\') {
            *id = format!("{head}\\…");
        }
    };
    for d in &mut r.docks {
        mask_id(&mut d.id);
        for n in &mut d.network {
            if let Some(mac) = &mut n.mac {
                *mac = format!("{}-XX-XX-XX", mac.get(..8).unwrap_or(""));
            }
            n.ipv4 = n.ipv4.iter().map(|_| "x.x.x.x".to_owned()).collect();
        }
        for row in &mut d.drivers {
            mask_id(&mut row.instance_id);
        }
    }
    r
}

fn opt<T: std::fmt::Display>(v: Option<T>) -> String {
    v.map_or_else(|| "?".into(), |v| v.to_string())
}

/// Plain text report for issues and support requests (pass a [`masked`] report)
pub fn to_text(r: &DockReport) -> String {
    use std::fmt::Write;
    let mut t = String::new();
    let driver = |d: &Option<super::DriverInfo>| match d {
        Some(d) => format!(
            "{} {} ({})",
            d.provider.as_deref().unwrap_or("?"),
            d.version.as_deref().unwrap_or("?"),
            d.inf.as_deref().unwrap_or("?")
        ),
        None => tr!("kein Treiber", "no driver"),
    };
    if r.docks.is_empty() {
        let _ = writeln!(t, "{}", tr!("Kein Dock erkannt.", "No dock detected."));
    }
    for d in &r.docks {
        let _ = writeln!(t, "== {} [{:?}] ==", d.name, d.kind);
        let slot = d.slot_label.clone().unwrap_or_else(|| "?".into());
        let guessed = if d.slot_guessed { tr!(" (vermutet)", " (assumed)") } else { String::new() };
        let _ = writeln!(t, "Slot: {slot}{guessed}, PD-Port: {}, Firmware: {}", opt(d.pd_port), d.firmware.as_deref().unwrap_or("?"));
        if let Some(p) = &d.power {
            let _ = writeln!(
                t,
                "{}: {:.1} V × {:.2} A = {:.1} W (max {} W, EPR {})",
                tr!("Strom", "Power"),
                p.voltage_v,
                p.current_a,
                p.power_w,
                opt(p.max_power_w.map(|w| format!("{w:.1}"))),
                p.epr_active
            );
        }
        for m in &d.monitors {
            let _ = writeln!(t, "Monitor: {} {:?} {}x{} @ {} Hz", m.name, m.output, opt(m.width), opt(m.height), opt(m.refresh_hz.map(|h| format!("{h:.0}"))));
        }
        for n in &d.network {
            let _ = writeln!(
                t,
                "{}: {} {} {} Mbit/s MAC {} – {}",
                tr!("Netzwerk", "Network"),
                n.name,
                if n.up { tr!("verbunden", "connected") } else { tr!("getrennt", "disconnected") },
                opt(n.speed_mbps),
                n.mac.as_deref().unwrap_or("?"),
                driver(&n.driver)
            );
        }
        for h in &d.hints {
            let _ = writeln!(t, "! {}", h.message);
        }
        let _ = writeln!(t, "-- {} --", tr!("Geräte und Treiber", "Devices and drivers"));
        for row in &d.drivers {
            let problem = row.problem.map(|c| format!(" [Code {c}]")).unwrap_or_default();
            let _ = writeln!(
                t,
                "{}{} ({}, {}) – {}{}",
                "  ".repeat(row.depth as usize),
                row.name,
                row.class.as_deref().unwrap_or("?"),
                row.hw_id.as_deref().unwrap_or("?"),
                driver(&row.driver),
                problem
            );
        }
        let _ = writeln!(t);
    }
    for m in &r.other_monitors {
        let _ = writeln!(t, "{}: {} {:?}", tr!("Weiterer Monitor", "Other monitor"), m.name, m.output);
    }
    t
}

#[cfg(test)]
mod tests;
