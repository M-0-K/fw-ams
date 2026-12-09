//! Tauri commands called by the UI.

use crate::charge::ChargeControl;
use crate::reset::{self, ResetReport, ResetRequest};
use crate::settings::Settings;
use crate::state::SharedState;
use crate::tuner::{HistorySample, SetupInfo, TunerView};
use crate::{flyout, show_main_window};
use fw_ams_core::dock::{self, DockReport};
use fw_ams_core::model::PdPort;
use fw_ams_core::{pdreset, Snapshot};
use fw_ams_i18n::tr;
use fw_ams_tuner::winpower::{self, PowerMode};
use fw_ams_tuner::{TunerConfig, TunerState};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_notification::NotificationExt;

#[tauri::command]
pub fn get_snapshot(state: State<SharedState>) -> Option<Snapshot> {
    state.latest.read().unwrap().clone()
}

/// Open the main window, optionally jumping to the details of one slot
#[tauri::command]
pub fn show_main(app: AppHandle, slot: Option<u8>) {
    flyout::hide(&app);
    show_main_window(&app);
    if let Some(slot) = slot {
        let _ = app.emit("navigate", slot);
    }
}

#[tauri::command]
pub fn test_notification(app: AppHandle) -> Result<(), String> {
    app.notification()
        .builder()
        .title("fw-ams")
        .body(fw_ams_i18n::tr("Benachrichtigungen funktionieren.", "Notifications work."))
        .show()
        .map_err(|e| e.to_string())
}

/// Language the UI should use ("system" resolved by the backend, same as for notifications)
#[tauri::command]
pub fn get_language() -> fw_ams_i18n::Lang {
    fw_ams_i18n::lang()
}

#[tauri::command]
pub fn get_settings(state: State<SharedState>) -> Settings {
    state.settings.read().unwrap().clone()
}

#[tauri::command]
pub fn set_settings(app: AppHandle, state: State<SharedState>, settings: Settings) -> Result<Settings, String> {
    state.commit_settings(&app, settings)
}

// Commands that take the collector, charge or card lock run off the main thread: the poller
// holds these locks during EC access, and a slow EC must not freeze the windows.

/// Forget the remembered card of one slot, or of all slots with `None`
#[tauri::command(async)]
pub fn forget_cards(state: State<'_, SharedState>, slot: Option<u8>) {
    let mut cards = state.cards.lock().unwrap();
    cards.forget(slot);
    state.save_cards(&cards);
    state.wake.notify();
}

/// Switch the extra features off or reset to factory settings; may show a UAC prompt
#[tauri::command(async)]
pub fn reset_system(app: AppHandle, state: State<'_, SharedState>, request: ResetRequest) -> ResetReport {
    reset::run(&app, &state, request)
}

#[tauri::command(async)]
pub fn get_charge_control(state: State<'_, SharedState>) -> ChargeControl {
    state.charge.lock().unwrap().view()
}

/// Reset the PD controller of `port` so its partners negotiate their USB-PD contract again
/// (#8). Returns the affected ports a few seconds later, with the new contract.
#[tauri::command(async)]
pub fn pd_renegotiate(state: State<'_, SharedState>, port: u8) -> Result<Vec<PdPort>, String> {
    if !state.settings.read().unwrap().advanced_features {
        return Err(tr("Nur mit eingeschalteten Zusatzfunktionen.", "Only with the extra features switched on.").into());
    }
    let snapshot = state.latest.read().unwrap().clone().ok_or_else(|| tr("Noch keine Daten.", "No data yet.").to_owned())?;
    let affected = pdreset::check(&snapshot, port)?;
    {
        let collector = state.collector.lock().unwrap();
        match collector.as_ref() {
            Some(c) => c
                .ec()
                .ok_or_else(|| tr("Kein EC-Zugriff", "No EC access").to_owned())?
                .pd_reset_controller(port)?,
            None => log::info!("mock: PD controller of port {port} reset"),
        }
    }
    log::info!("PD controller of ports {affected:?} reset to renegotiate");
    // Partners need a moment to attach and negotiate again
    std::thread::sleep(std::time::Duration::from_secs(3));
    state.wake.notify();
    std::thread::sleep(std::time::Duration::from_millis(500));
    let latest = state.latest.read().unwrap().clone().unwrap_or(snapshot);
    Ok(latest.ports.into_iter().filter(|p| affected.contains(&p.index)).collect())
}

/// Docks with monitors, network and drivers. Reads the OS each time (a few hundred ms), so
/// the page polls it only while open.
#[tauri::command(async)]
pub fn get_dock(state: State<'_, SharedState>) -> Result<DockReport, String> {
    let snapshot = state.latest.read().unwrap().clone().ok_or_else(|| tr("Noch keine Daten.", "No data yet.").to_owned())?;
    Ok(if state.mock { dock::mock(&snapshot) } else { dock::read(&snapshot) })
}

/// Dock report as plain text for issues, with MAC, IP addresses and serial numbers masked
#[tauri::command(async)]
pub fn get_dock_text(state: State<'_, SharedState>) -> Result<String, String> {
    let report = get_dock(state)?;
    Ok(dock::report::to_text(&dock::report::masked(&report)))
}

#[tauri::command(async)]
pub fn charge_full_once(state: State<'_, SharedState>) -> Result<ChargeControl, String> {
    let collector = state.collector.lock().unwrap();
    let mut charge = state.charge.lock().unwrap();
    charge.full_once(collector.as_ref())?;
    Ok(charge.view())
}

#[tauri::command(async)]
pub fn charge_full_once_cancel(state: State<'_, SharedState>) -> ChargeControl {
    let mut charge = state.charge.lock().unwrap();
    charge.cancel_full_once();
    let view = charge.view();
    drop(charge);
    // Write the limit now instead of on the next poll
    state.wake.notify();
    view
}

#[tauri::command]
pub fn get_tuner(state: State<SharedState>) -> Option<TunerView> {
    state.tuner.latest()
}

/// Service / driver installation state, also while the extra features are off
#[tauri::command]
pub fn get_setup(state: State<SharedState>) -> SetupInfo {
    state.tuner.setup()
}

#[tauri::command]
pub fn get_history(state: State<SharedState>) -> Vec<HistorySample> {
    state.tuner.history()
}

#[tauri::command(async)]
pub fn tuner_set_config(state: State<'_, SharedState>, config: TunerConfig) -> Result<TunerState, String> {
    state.tuner.set_config(config)
}

#[tauri::command(async)]
pub fn tuner_reset(state: State<'_, SharedState>) -> Result<TunerState, String> {
    state.tuner.reset()
}

/// Shows a UAC prompt, so it must not block the main thread
#[tauri::command(async)]
pub fn tuner_install(state: State<'_, SharedState>) -> Result<(), String> {
    state.tuner.install()
}

/// Keeps the profiles for a later reinstall; the power plan is restored by the service
#[tauri::command(async)]
pub fn tuner_uninstall(state: State<'_, SharedState>) -> Result<(), String> {
    state.tuner.uninstall(false)
}

#[tauri::command]
pub fn set_power_mode(mode: PowerMode) -> Result<(), String> {
    winpower::set_power_mode(mode)
}

/// Opens the PawnIO download page in the default browser
#[tauri::command]
pub fn open_pawnio_site() -> Result<(), String> {
    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg("https://pawnio.eu/")
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        Err(fw_ams_i18n::tr!("Nur unter Windows verfügbar", "Only available on Windows"))
    }
}
