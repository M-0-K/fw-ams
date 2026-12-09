//! Active displays from the Windows display configuration (QueryDisplayConfig): connector
//! type, resolution, refresh rate, EDID name and the monitor's device instance.

use super::devtree::parse_sz;
use super::model::{MonitorOutput, RawMonitor};
use super::monitor_instance_id;
use windows_sys::Win32::Devices::Display::{
    DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QueryDisplayConfig, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
    DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EXTERNAL, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_USB_TUNNEL,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DVI, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HDMI, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INDIRECT_VIRTUAL,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INDIRECT_WIRED, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_MIRACAST, DISPLAYCONFIG_PATH_INFO,
    DISPLAYCONFIG_TARGET_DEVICE_NAME, DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY, QDC_ONLY_ACTIVE_PATHS,
};
use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS};

pub fn read_monitors() -> Vec<RawMonitor> {
    let Some((paths, modes)) = query() else { return vec![] };
    paths
        .iter()
        .map(|p| {
            let t = &p.targetInfo;
            // SAFETY: with QDC_ONLY_ACTIVE_PATHS the union holds the mode index
            let source_idx = unsafe { p.sourceInfo.Anonymous.modeInfoIdx } as usize;
            let size = modes
                .get(source_idx)
                .filter(|m| m.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE)
                // SAFETY: infoType says the union holds a source mode
                .map(|m| unsafe { (m.Anonymous.sourceMode.width, m.Anonymous.sourceMode.height) });
            let refresh = (t.refreshRate.Denominator != 0)
                .then(|| t.refreshRate.Numerator as f32 / t.refreshRate.Denominator as f32);
            let (name, path) = target_name(p);
            RawMonitor {
                instance_id: path.as_deref().and_then(monitor_instance_id),
                name,
                output: output_kind(t.outputTechnology),
                width: size.map(|s| s.0),
                height: size.map(|s| s.1),
                refresh_hz: refresh,
            }
        })
        .collect()
}

fn query() -> Option<(Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>)> {
    // The configuration may change between the size query and the read: retry
    for _ in 0..3 {
        let (mut np, mut nm) = (0u32, 0u32);
        // SAFETY: valid out pointers
        if unsafe { GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm) } != ERROR_SUCCESS {
            return None;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
        // SAFETY: buffers sized as reported, no topology id with QDC_ONLY_ACTIVE_PATHS
        let r = unsafe {
            QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut np,
                paths.as_mut_ptr(),
                &mut nm,
                modes.as_mut_ptr(),
                std::ptr::null_mut(),
            )
        };
        match r {
            ERROR_SUCCESS => {
                paths.truncate(np as usize);
                modes.truncate(nm as usize);
                return Some((paths, modes));
            }
            ERROR_INSUFFICIENT_BUFFER => continue,
            e => {
                log::warn!("QueryDisplayConfig failed: {e}");
                return None;
            }
        }
    }
    None
}

/// EDID friendly name and monitor device path of a path's target
fn target_name(p: &DISPLAYCONFIG_PATH_INFO) -> (Option<String>, Option<String>) {
    let mut req = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
    req.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
    req.header.size = std::mem::size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
    req.header.adapterId = p.targetInfo.adapterId;
    req.header.id = p.targetInfo.id;
    // SAFETY: header describes the request struct it is embedded in
    if unsafe { DisplayConfigGetDeviceInfo(&mut req.header) } != ERROR_SUCCESS as i32 {
        return (None, None);
    }
    let some = |s: String| (!s.trim().is_empty()).then(|| s.trim().to_owned());
    (
        some(parse_sz(&req.monitorFriendlyDeviceName)),
        some(parse_sz(&req.monitorDevicePath)),
    )
}

fn output_kind(t: DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY) -> MonitorOutput {
    match t {
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL
        | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED
        | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS => MonitorOutput::Internal,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EXTERNAL => MonitorOutput::DisplayPort,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_USB_TUNNEL => MonitorOutput::DisplayPortTunnel,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HDMI => MonitorOutput::Hdmi,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DVI => MonitorOutput::Dvi,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INDIRECT_WIRED | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INDIRECT_VIRTUAL => {
            MonitorOutput::Indirect
        }
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_MIRACAST => MonitorOutput::Wireless,
        _ => MonitorOutput::Other,
    }
}
