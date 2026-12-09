//! `fw-ams charge`: charge limit debugging (issue #5, "charge to 100 % once").

use fw_ams_core::source::ec::EcSource;
use std::time::{Duration, Instant};

pub fn run(args: &[String]) {
    let Some(ec) = EcSource::open() else {
        eprintln!("Kein EC-Zugriff");
        std::process::exit(1);
    };
    match args.first().map(String::as_str) {
        Some("get") => println!("Ladelimit (min, max): {:?}", ec.charge_limit()),
        Some("override") => match ec.charge_limit_override(ec.charge_limit().unwrap_or((0, 100))) {
            Ok(()) => println!("Override gesendet"),
            Err(e) => {
                eprintln!("Override: {e}");
                std::process::exit(1);
            }
        },
        Some("watch") => {
            let secs: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(30);
            let read_limit = args.iter().any(|a| a == "--get");
            watch(&ec, Duration::from_secs(secs), read_limit);
        }
        _ => {
            eprintln!(
                "Verwendung: fw-ams charge get | override | watch [Sekunden] [--get]\n  \
                 watch: Ladestrom je Sekunde; --get liest dabei das Ladelimit wie die App"
            );
            std::process::exit(2);
        }
    }
}

fn watch(ec: &EcSource, total: Duration, read_limit: bool) {
    let start = Instant::now();
    while start.elapsed() < total {
        let limit = if read_limit { format!("  Limit {:?}", ec.charge_limit()) } else { String::new() };
        match ec.power().and_then(|p| p.battery.map(|b| (p.ac_present, b))) {
            Some((ac, b)) => println!(
                "{:>3} s  AC {}  {:>5} mA  lädt {}  {} / {} mAh{limit}",
                start.elapsed().as_secs(),
                if ac { "ja" } else { "nein" },
                b.rate_ma,
                if b.charging { "ja" } else { "nein" },
                b.remaining_mah,
                b.full_mah,
            ),
            None => println!("{:>3} s  kein Akkuwert{limit}", start.elapsed().as_secs()),
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}
