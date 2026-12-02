//! Known Framework expansion cards: USB IDs, names and what they do.

use crate::model::CardKind;
use fw_ams_i18n::{lang, tr, Lang};

/// The German or the English one of two values
fn pick<T>(de: T, en: T) -> T {
    match lang() {
        Lang::De => de,
        Lang::En => en,
    }
}

pub struct CardType {
    pub kind: CardKind,
    pub name: &'static str,
    pub features: &'static [&'static str],
}

/// Sources: framework_lib (ccgx/hid.rs, audio_card.rs), Gentoo/Arch wiki "Framework Expansion Cards"
const BY_USB_ID: &[(u16, u16, CardKind)] = &[
    (0x32ac, 0x0002, CardKind::Hdmi),
    (0x32ac, 0x0003, CardKind::DisplayPort),
    (0x32ac, 0x0010, CardKind::Audio),
    (0x32ac, 0x0009, CardKind::Sd),
    (0x090c, 0x3350, CardKind::MicroSd),
    (0x13fe, 0x6500, CardKind::Storage),
    (0x0bda, 0x8156, CardKind::Ethernet),
];

pub fn kind_by_usb_id(vid: u16, pid: u16) -> Option<CardKind> {
    BY_USB_ID
        .iter()
        .find(|(v, p, _)| *v == vid && *p == pid)
        .map(|(_, _, k)| *k)
}

pub fn card_type(kind: CardKind) -> CardType {
    let (name, features): (&str, &[&str]) = match kind {
        CardKind::EmptyOrPassive => (
            tr("Leer / passive Karte", "Empty / passive card"),
            pick(
                &["Kein Gerät erkannt – Slot leer oder USB-C-Karte ohne angeschlossenes Gerät"],
                &["No device detected – slot empty or USB-C card without a connected device"],
            ),
        ),
        CardKind::UsbC => (
            "USB-C",
            pick(
                &[
                    "Passive Durchleitung des Slot-USB-C-Ports",
                    "USB-PD Laden (Sink/Source)",
                    "DisplayPort Alt Mode (wenn der Slot es unterstützt)",
                    "USB4/Thunderbolt in USB4-fähigen Slots",
                ],
                &[
                    "Passive pass-through of the slot's USB-C port",
                    "USB PD charging (sink/source)",
                    "DisplayPort Alt Mode (if the slot supports it)",
                    "USB4/Thunderbolt in USB4 capable slots",
                ],
            ),
        ),
        CardKind::UsbA => (
            "USB-A",
            pick(
                &[
                    "USB 3.2 Gen 2 (10 Gbit/s) Typ-A Buchse",
                    "5 V Versorgung, kein USB-PD",
                    "Aktiver Redriver – erhöht Standby-Verbrauch",
                ],
                &[
                    "USB 3.2 Gen 2 (10 Gbit/s) Type-A socket",
                    "5 V supply, no USB PD",
                    "Active redriver – raises standby power draw",
                ],
            ),
        ),
        CardKind::Hdmi => (
            "HDMI",
            pick(
                &[
                    "HDMI 2.0b, bis 4K60",
                    "Nutzt DisplayPort Alt Mode (DP→HDMI-Wandler)",
                    "Billboard-Gerät über USB 2.0 (Firmware-Info/Update)",
                ],
                &[
                    "HDMI 2.0b, up to 4K60",
                    "Uses DisplayPort Alt Mode (DP→HDMI converter)",
                    "Billboard device over USB 2.0 (firmware info/update)",
                ],
            ),
        ),
        CardKind::DisplayPort => (
            "DisplayPort",
            pick(
                &[
                    "DisplayPort 1.4, bis 8K60 / 4K120 (je nach Slot/GPU)",
                    "Nutzt DisplayPort Alt Mode",
                    "Billboard-Gerät über USB 2.0 (Firmware-Info/Update)",
                ],
                &[
                    "DisplayPort 1.4, up to 8K60 / 4K120 (depending on slot/GPU)",
                    "Uses DisplayPort Alt Mode",
                    "Billboard device over USB 2.0 (firmware info/update)",
                ],
            ),
        ),
        CardKind::Audio => (
            "Audio",
            pick(
                &["3,5-mm-Klinke, USB Audio Class", "Hi-Res Audio DAC/ADC"],
                &["3.5 mm jack, USB Audio Class", "Hi-Res audio DAC/ADC"],
            ),
        ),
        CardKind::Sd => (
            "SD",
            pick(
                &["SD-Kartenleser, UHS-I", "USB 3.2 Gen 1 Massenspeicher"],
                &["SD card reader, UHS-I", "USB 3.2 Gen 1 mass storage"],
            ),
        ),
        CardKind::MicroSd => (
            "microSD",
            pick(
                &["microSD-Kartenleser, UHS-I", "USB 3.2 Gen 1 Massenspeicher"],
                &["microSD card reader, UHS-I", "USB 3.2 Gen 1 mass storage"],
            ),
        ),
        CardKind::Storage => (
            tr("Speicher (SSD)", "Storage (SSD)"),
            pick(
                &["USB 3.2 Gen 2 Massenspeicher (UAS)", "250 GB / 1 TB"],
                &["USB 3.2 Gen 2 mass storage (UAS)", "250 GB / 1 TB"],
            ),
        ),
        CardKind::Ethernet => (
            tr("Ethernet 2,5 Gbit", "Ethernet 2.5 Gbit"),
            pick(
                &["Realtek RTL8156, 2.5GBASE-T", "USB 3.2 Gen 1, Treiber r8152"],
                &["Realtek RTL8156, 2.5GBASE-T", "USB 3.2 Gen 1, driver r8152"],
            ),
        ),
        CardKind::Unknown => (tr("Unbekannt", "Unknown"), &[]),
    };
    CardType {
        kind,
        name,
        features,
    }
}

/// Cards that need a display-capable slot
pub fn needs_display(kind: CardKind) -> bool {
    matches!(kind, CardKind::Hdmi | CardKind::DisplayPort)
}
