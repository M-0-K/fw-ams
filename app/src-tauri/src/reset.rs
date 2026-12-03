//! Switching the extra features off and the factory reset: undo everything fw-ams changed on
//! the system and report each step, so the user sees what is back to normal.
//!
//! - CPU tuning: profiles cleared, SMU and Windows power plan values back to their originals
//!   (via the service; uninstalling it restores the power plan as well)
//! - charge limit back to the EC's own value, charge current limit removed
//! - power saver left, previous Windows power mode restored
//! - settings: extra features off (or everything to defaults), autostart entry removed
//! - card memory cleared (factory reset only)
//!
//! [`headless`] is the part the Windows uninstaller runs (`fw-ams-app --restore-system`); the
//! service is removed by the uninstaller itself (`fw-ams-service uninstall --purge`).

use crate::charge::ChargeController;
use crate::settings::{BatterySettings, Settings};
use crate::state::AppState;
use crate::store::{self, Paths};
use fw_ams_core::Collector;
use fw_ams_i18n::tr;
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ResetRequest {
    /// All settings to their defaults and the card memory cleared. Otherwise only the extra
    /// features are switched off.
    pub factory: bool,
    /// Also uninstall the helper service and delete its profiles (UAC prompt)
    pub remove_service: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum StepResult {
    Done,
    /// Nothing to do
    Skipped,
    Failed,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ResetStep {
    pub label: String,
    pub result: StepResult,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ResetReport {
    pub steps: Vec<ResetStep>,
}

impl ResetReport {
    fn push(&mut self, label: &str, result: StepResult, detail: impl Into<Option<String>>) {
        self.steps.push(ResetStep {
            label: label.into(),
            result,
            detail: detail.into(),
        });
    }

    fn outcome(&mut self, label: &str, r: Result<String, String>) {
        match r {
            Ok(d) => self.push(label, StepResult::Done, d),
            Err(e) => self.push(label, StepResult::Failed, e),
        }
    }
}

pub fn run(app: &AppHandle, state: &AppState, req: ResetRequest) -> ResetReport {
    let mut report = ResetReport::default();

    // Settings first, under the poller's locks, so it cannot write the old values again
    {
        let collector = state.collector.lock().unwrap();
        let mut charge = state.charge.lock().unwrap();
        let old = state.settings.read().unwrap().clone();
        let new = if req.factory {
            Settings::default()
        } else {
            Settings {
                advanced_features: false,
                battery: BatterySettings::default(),
                ..old.clone()
            }
        };
        let label = if req.factory {
            tr("Einstellungen", "Settings")
        } else {
            tr("Erweiterte Funktionen", "Advanced features")
        };
        let detail = match (req.factory, old.autostart && !new.autostart) {
            (true, true) => tr!("Werkseinstellungen, Autostart-Eintrag entfernt", "Factory settings, autostart entry removed"),
            (true, false) => tr!("Werkseinstellungen", "Factory settings"),
            (false, _) => tr!("ausgeschaltet – fw-ams überwacht nur noch", "switched off – fw-ams only monitors now"),
        };
        report.outcome(label, state.commit_settings(app, new).map(|_| detail));
        report.outcome(tr("Akku", "Battery"), charge.restore(collector.as_ref()));
    }

    let saver = if state.saver.lock().unwrap().stop(&state.tuner) {
        (
            StepResult::Done,
            tr(
                "beendet, vorheriger Windows-Energiemodus wiederhergestellt",
                "ended, previous Windows power mode restored",
            ),
        )
    } else {
        (StepResult::Skipped, tr("war nicht aktiv", "was not active"))
    };
    report.push(tr("Energiesparmodus", "Power saver"), saver.0, saver.1.to_string());

    tuner_steps(state, req, &mut report);

    if req.factory {
        let mut cards = state.cards.lock().unwrap();
        cards.forget(None);
        state.save_cards(&cards);
        report.push(tr("Gemerkte Karten", "Remembered cards"), StepResult::Done, tr!("gelöscht", "deleted"));
    }
    state.wake.notify();
    log::info!("reset ({req:?}): {:?}", report.steps);
    report
}

fn tuner_steps(state: &AppState, req: ResetRequest, report: &mut ResetReport) {
    const LABEL: &str = "CPU-Tuning";
    let tuner = &state.tuner;
    if tuner.is_mock() {
        report.outcome(LABEL, tuner.reset().map(|_| tr!("Simulation zurückgesetzt", "Simulation reset")));
        return;
    }
    let setup = tuner.setup();
    if !setup.service_installed {
        report.push(
            LABEL,
            StepResult::Skipped,
            tr!("Hilfsdienst nicht installiert – nichts verändert", "Helper service not installed – nothing changed"),
        );
    } else if setup.service_running {
        report.outcome(
            LABEL,
            tuner.reset().map(|_| {
                tr!(
                    "Profile geleert, Powerlimits, Curve Optimizer und Windows-Energieplan auf Standard",
                    "Profiles cleared, power limits, Curve Optimizer and Windows power plan back to default"
                )
            }),
        );
    } else if req.remove_service {
        report.push(
            LABEL,
            StepResult::Skipped,
            tr!(
                "Hilfsdienst läuft nicht – die Deinstallation stellt den Energieplan wieder her, \
                 SMU-Werte gelten nur bis zum Neustart",
                "Helper service not running – uninstalling restores the power plan, \
                 SMU values only last until the next restart"
            ),
        );
    } else {
        report.push(
            LABEL,
            StepResult::Failed,
            tr!(
                "Hilfsdienst installiert, aber nicht erreichbar – gespeicherte Profile würden beim \
                 nächsten Start wieder angewendet. Hilfsdienst mit entfernen.",
                "Helper service installed but not reachable – stored profiles would be applied \
                 again on the next start. Remove the helper service as well."
            ),
        );
    }

    if req.remove_service && setup.service_installed {
        report.outcome(
            tr("Hilfsdienst", "Helper service"),
            tuner
                .uninstall(true)
                .map(|_| tr!("entfernt, Profile und Protokoll gelöscht", "removed, profiles and log deleted")),
        );
    }
    if req.factory && setup.pawnio_installed {
        report.push(
            tr("PawnIO-Treiber", "PawnIO driver"),
            StepResult::Skipped,
            tr!(
                "separat installiert – bei Bedarf unter Windows-Einstellungen → Apps deinstallieren",
                "installed separately – uninstall under Windows Settings → Apps if needed"
            ),
        );
    }
}

/// `fw-ams-app --restore-system`, run by the uninstaller without UI: the charge limit goes back
/// to the EC's own value and the charge current limit is removed. Needs no admin rights.
/// Returns the process exit code.
pub fn headless() -> i32 {
    let Some(dir) = store::config_dir() else {
        eprintln!("Kein App-Konfigurationsordner gefunden");
        return 1;
    };
    let paths = Paths::new(&dir, false);
    let collector = Collector::new();
    let mut charge = ChargeController::new(false, paths.charge);
    match charge.restore(Some(&collector)) {
        Ok(done) => {
            println!("Akku: {done}");
            0
        }
        Err(e) => {
            eprintln!("Akku: {e}");
            1
        }
    }
}
