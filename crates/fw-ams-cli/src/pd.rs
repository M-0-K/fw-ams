//! `fw-ams pd reset <port>`: renegotiate the USB-PD contracts of one PD controller (issue #8).

use fw_ams_core::source::ec::{self, EcSource};
use std::time::Duration;

pub fn run(args: &[String]) {
    let Some(ec) = EcSource::open() else {
        eprintln!("Kein EC-Zugriff");
        std::process::exit(1);
    };
    let port: Option<u8> = args.get(1).and_then(|p| p.parse().ok());
    let result = match (args.first().map(String::as_str), port) {
        (Some("reset"), Some(p)) => reset(&ec, p),
        _ => {
            eprintln!("Verwendung: fw-ams pd reset <Port>   (Port 0–3 = PD-Index, betrifft auch den Nachbarport)");
            std::process::exit(2);
        }
    };
    if let Err(e) = result {
        eprintln!("Fehler: {e}");
        std::process::exit(1);
    }
}

/// Resets the controller and prints partner and voltage of every port for a few seconds
fn reset(source: &EcSource, port: u8) -> Result<(), String> {
    let show = |when: &str| {
        let power = source.pd_power();
        let ports: Vec<String> = source
            .pd_states()
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let mv = power.get(i).copied().flatten().map(|p| p.voltage_now_mv).unwrap_or(0);
                format!("{i}:{:?} {mv} mV", s.map(|s| s.partner()))
            })
            .collect();
        println!("{when:<7} {}", ports.join("  "));
    };
    if let Some(n) = ec::pd_neighbour(port) {
        println!("Setzt den PD-Controller von Port {port} und {n} zurück");
    }
    show("vorher");
    source.pd_reset_controller(port)?;
    for _ in 0..12 {
        std::thread::sleep(Duration::from_millis(500));
        show("danach");
    }
    Ok(())
}
