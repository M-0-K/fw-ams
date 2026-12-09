//! Docking stations: everything attached behind one USB-C slot (hub, NIC, displays, audio)
//! with the driver of each device.
//!
//! [`devtree`] reads the raw device tree, [`report`] finds the docks in it and ties monitors,
//! network adapters and the USB-PD state to them.

pub mod devtree;
pub mod model;
pub mod report;
pub mod sample;
#[cfg(windows)]
mod win_display;
#[cfg(windows)]
mod win_net;
#[cfg(windows)]
mod windows;

pub use devtree::{DevNode, DeviceTree, DriverInfo};
pub use model::*;
pub use report::{monitor_instance_id, DockInput};

use crate::cards::slots;
use crate::model::Snapshot;

/// Reads everything the dock page needs from the OS (Windows only for now)
pub fn read_input() -> DockInput {
    #[cfg(windows)]
    {
        DockInput {
            tree: devtree::read(false),
            monitors: win_display::read_monitors(),
            adapters: win_net::read_adapters(),
            usb_links: windows::usb_links(),
        }
    }
    #[cfg(not(windows))]
    {
        DockInput::default()
    }
}

/// Dock page for `--mock`: the TB16 sample on the mock laptop
pub fn mock(snapshot: &Snapshot) -> DockReport {
    let mut report = report::build(&sample::input(), snapshot, &slots::layout(snapshot.system.model));
    report.supported = true;
    report
}

/// Reads the OS and builds the dock report for the current snapshot
pub fn read(snapshot: &Snapshot) -> DockReport {
    let start = std::time::Instant::now();
    let input = read_input();
    let mut report = report::build(&input, snapshot, &slots::layout(snapshot.system.model));
    report.read_ms = start.elapsed().as_millis() as u64;
    report
}
