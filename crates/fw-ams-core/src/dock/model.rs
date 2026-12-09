//! Data model of the dock page, exported to TypeScript. The `Raw*` types are what the OS
//! readers deliver; [`super::report`] turns them into a [`DockReport`].

use super::devtree::DriverInfo;
use crate::model::{Hint, UsbSpeed};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One active display path as Windows reports it
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RawMonitor {
    /// Device instance of the monitor, e.g. `DISPLAY\DELA0E7\5&e869f29&0&UID279`
    pub instance_id: Option<String>,
    /// Name from the EDID, e.g. "DELL S2417DG"
    pub name: Option<String>,
    pub output: MonitorOutput,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub refresh_hz: Option<f32>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MonitorOutput {
    /// Built-in panel
    Internal,
    DisplayPort,
    /// DisplayPort tunnelled through USB4/Thunderbolt
    DisplayPortTunnel,
    Hdmi,
    Dvi,
    /// Indirect display driver, e.g. DisplayLink
    Indirect,
    Wireless,
    #[default]
    Other,
}

/// One network adapter as Windows reports it
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RawNetAdapter {
    /// Interface GUID, the same as `NetCfgInstanceId` of its device node
    pub guid: String,
    /// Connection name, e.g. "Ethernet 3"
    pub name: Option<String>,
    pub description: Option<String>,
    /// "AA-BB-CC-DD-EE-FF"
    pub mac: Option<String>,
    pub up: bool,
    /// Link speed in bit/s (receive direction)
    #[ts(type = "number | null")]
    pub speed_bps: Option<u64>,
    pub ipv4: Vec<String>,
}

/// Negotiated speed of one USB device, keyed by its device instance
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UsbLink {
    pub instance_id: String,
    pub speed: UsbSpeed,
    /// bcdUSB, e.g. "3.20": what the device supports
    pub usb_version: String,
}

/// Everything the dock page shows
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DockReport {
    pub docks: Vec<Dock>,
    /// External monitors that could not be assigned to a dock (expansion card, other port,
    /// or more than one candidate)
    pub other_monitors: Vec<DockMonitor>,
    /// The OS can be read for docks (false on Linux for now)
    pub supported: bool,
    /// Milliseconds the read took
    #[ts(type = "number")]
    pub read_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Dock {
    /// Instance id of the node the dock was found by
    pub id: String,
    pub name: String,
    pub vendor: Option<String>,
    pub kind: DockKind,
    pub slot: Option<u8>,
    pub slot_label: Option<String>,
    /// The slot was found from the PD state (only one candidate), not from a calibrated port
    pub slot_guessed: bool,
    pub pd_port: Option<u8>,
    /// Firmware version reported by the dock (USB bcdDevice or router revision), if any
    pub firmware: Option<String>,
    pub power: Option<DockPower>,
    pub monitors: Vec<DockMonitor>,
    pub network: Vec<DockNetwork>,
    /// Physical devices: built into the dock and plugged into it
    pub devices: Vec<DockDevice>,
    /// Every device node of the dock with its driver
    pub drivers: Vec<DockDriverRow>,
    pub hints: Vec<Hint>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DockKind {
    /// Thunderbolt 3/4 dock (PCIe and DisplayPort tunnelled)
    Thunderbolt,
    /// USB4 dock
    Usb4,
    /// USB-C dock: USB hub plus DisplayPort Alt Mode
    UsbC,
    /// Displays driven over USB by DisplayLink
    DisplayLink,
    /// Plain USB hub without network or display
    Hub,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DockPower {
    /// The dock charges the laptop (otherwise the laptop powers the dock)
    pub charges_laptop: bool,
    pub voltage_v: f32,
    pub current_a: f32,
    pub power_w: f32,
    /// Most the dock offers
    pub max_power_w: Option<f32>,
    pub pd_contract: bool,
    pub epr_active: bool,
    /// The EC charges from this port right now
    pub active_charger: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DockMonitor {
    pub name: String,
    /// Manufacturer from the EDID vendor code, e.g. "Dell"
    pub manufacturer: Option<String>,
    pub output: MonitorOutput,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub refresh_hz: Option<f32>,
    /// Only assigned by elimination (one DisplayPort source among the ports)
    pub likely: bool,
    pub driver: Option<DriverInfo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DockNetwork {
    pub name: String,
    /// Connection name in Windows, e.g. "Ethernet 3"
    pub connection: Option<String>,
    pub hw_id: Option<String>,
    pub up: bool,
    #[ts(type = "number | null")]
    pub speed_mbps: Option<u64>,
    pub mac: Option<String>,
    pub ipv4: Vec<String>,
    pub driver: Option<DriverInfo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DockDevice {
    pub name: String,
    /// What it is, e.g. "Netzwerk", "Tastatur", "USB-Hub" (current language)
    pub kind: String,
    pub hw_id: Option<String>,
    /// Part of the dock (hub, NIC, audio) rather than plugged into it
    pub built_in: bool,
    pub speed: Option<UsbSpeed>,
    pub usb_version: Option<String>,
    /// Main driver of the device (the most specific function)
    pub driver: Option<DriverInfo>,
    /// Device manager problem code of any of its functions
    pub problem: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DockDriverRow {
    pub depth: u32,
    pub name: String,
    pub class: Option<String>,
    pub hw_id: Option<String>,
    pub instance_id: String,
    pub driver: Option<DriverInfo>,
    pub started: bool,
    pub problem: Option<u32>,
}
