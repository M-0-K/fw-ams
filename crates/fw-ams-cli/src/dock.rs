//! `fw-ams dock`: detected docks with monitors, network and drivers. `--tree` prints the raw
//! device tree below each USB root port and USB4 router, `--json` the whole tree for test
//! fixtures, `--report` the dock report as JSON.

use fw_ams_core::cards::slots;
use fw_ams_core::dock::{devtree, DevNode, DeviceTree};
use fw_ams_core::source::ec;
use std::collections::BTreeSet;

pub fn run(args: &[String]) {
    if !args.iter().any(|a| a == "--tree" || a == "--json") {
        let snapshot = if args.iter().any(|a| a == "--mock") {
            fw_ams_core::mock::snapshot()
        } else {
            fw_ams_core::collector::Collector::new().snapshot()
        };
        let report = fw_ams_core::dock::read(&snapshot);
        if args.iter().any(|a| a == "--report") {
            println!("{}", serde_json::to_string_pretty(&report).unwrap());
        } else {
            print!("{}", fw_ams_core::dock::report::to_text(&report));
            eprintln!("gelesen in {} ms", report.read_ms);
        }
        return;
    }
    let started = std::time::Instant::now();
    let json = args.iter().any(|a| a == "--json");
    // The JSON dump is a test fixture: names and drivers of all nodes
    let tree = devtree::read(json);
    let elapsed = started.elapsed();
    if json {
        println!("{}", serde_json::to_string_pretty(&tree).unwrap());
        return;
    }
    print_tree(&tree);
    eprintln!("\n{} Geräte gelesen in {} ms", tree.nodes.len(), elapsed.as_millis());
}

fn print_tree(tree: &DeviceTree) {
    let layout = slots::layout(ec::read_smbios().model);
    let slot_of = |port: &str| {
        layout
            .iter()
            .find(|s| s.usb_ports.iter().any(|p| p.eq_ignore_ascii_case(port)))
            .map(|s| format!("Slot {} · {}", s.number, s.location.label))
    };

    let ports: BTreeSet<&str> = tree.nodes.iter().filter_map(|n| n.root_port.as_deref()).collect();
    if ports.is_empty() {
        println!("Keine USB-Geräte mit Root-Port gefunden.");
    }
    for port in ports {
        let title = slot_of(port).unwrap_or_else(|| "intern / nicht kalibriert".into());
        println!("\n{title}  ({port})");
        // Topmost nodes of this port: their parent is above the port (root hub)
        let tops = tree.nodes.iter().filter(|n| {
            n.root_port.as_deref() == Some(port)
                && n.parent
                    .as_deref()
                    .and_then(|p| tree.get(p))
                    .is_none_or(|p| p.root_port.as_deref() != Some(port))
        });
        for top in tops {
            print_subtree(tree, top);
        }
    }

    let routers: Vec<&DevNode> = tree
        .nodes
        .iter()
        .filter(|n| devtree::is_usb4_router(n))
        .collect();
    if !routers.is_empty() {
        println!("\nUSB4 / Thunderbolt");
        for r in routers {
            print_subtree(tree, r);
        }
    }

    let tunnels: Vec<&DevNode> = tree.nodes.iter().filter(|n| tree.is_tunnel_top(n)).collect();
    if !tunnels.is_empty() {
        println!("\nPCIe über USB4 / Thunderbolt");
        for t in tunnels {
            print_subtree(tree, t);
        }
    }
}

fn print_subtree(tree: &DeviceTree, top: &DevNode) {
    let base = tree.depth(&top.instance_id);
    print_node(top, 1);
    let mut hidden: Vec<String> = Vec::new();
    for n in tree.descendants(&top.instance_id) {
        if hidden.iter().any(|h| n.parent.as_deref() == Some(h.as_str())) {
            hidden.push(n.instance_id.clone());
            continue;
        }
        let level = 1 + tree.depth(&n.instance_id) - base;
        print_node(n, level);
        // Paired wireless devices are not attached to the slot
        if devtree::is_bluetooth_radio(n) {
            let below = tree.descendants(&n.instance_id).len();
            if below > 0 {
                println!("{}    ({below} gekoppelte Bluetooth-Einträge ausgeblendet)", "  ".repeat(level));
            }
            hidden.push(n.instance_id.clone());
        }
    }
}

fn print_node(n: &DevNode, level: usize) {
    let indent = "  ".repeat(level);
    let name = n.name.as_deref().unwrap_or("?");
    let mut line = format!("{indent}{name}");
    if let Some(bus) = n.bus_name.as_deref().filter(|b| *b != name) {
        line.push_str(&format!(" „{bus}“"));
    }
    if let Some(id) = &n.hw_id {
        line.push_str(&format!("  {id}"));
    }
    line.push_str(&format!("  [{}]", n.class.as_deref().unwrap_or("-")));
    if n.in_local_machine == Some(false) {
        line.push_str("  extern");
    }
    println!("{line}");

    let pad = format!("{indent}    ");
    match &n.driver {
        Some(d) => println!(
            "{pad}Treiber: {} {} ({}) {} {}",
            d.provider.as_deref().unwrap_or("?"),
            d.version.as_deref().unwrap_or("?"),
            d.date.as_deref().unwrap_or("?"),
            d.inf.as_deref().unwrap_or(""),
            d.service.as_deref().map(|s| format!("· Dienst {s}")).unwrap_or_default(),
        ),
        None => println!("{pad}Treiber: keiner"),
    }
    if let Some(p) = n.problem {
        println!("{pad}PROBLEM: Code {p} – {}", problem_text(p));
    } else if !n.started {
        println!("{pad}nicht gestartet");
    }
}

/// Device manager problem codes that matter for docks
fn problem_text(code: u32) -> &'static str {
    match code {
        1 => "nicht richtig konfiguriert",
        10 => "Gerät kann nicht gestartet werden",
        18 | 28 => "kein Treiber installiert",
        22 => "deaktiviert",
        24 => "nicht vorhanden oder nicht alle Treiber installiert",
        31 => "Treiber lädt nicht",
        39 => "Treiber beschädigt oder fehlt",
        43 => "Gerät hat einen Fehler gemeldet",
        45 => "nicht angeschlossen",
        52 => "Treibersignatur ungültig",
        _ => "siehe Geräte-Manager",
    }
}
