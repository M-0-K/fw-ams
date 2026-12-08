//! Docking stations: everything attached behind one USB-C slot (hub, NIC, displays, audio)
//! with the driver of each device.
//!
//! Phase 1: the raw device tree ([`devtree`]). Dock detection builds on it.

pub mod devtree;
#[cfg(windows)]
mod windows;

pub use devtree::{DevNode, DeviceTree, DriverInfo};
