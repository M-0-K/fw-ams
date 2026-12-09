//! Charge limit and charge current control through the EC (no admin rights needed).
//!
//! Keeps what was sent and compares it with what the EC reports, using the same status
//! model as the CPU tuner so the UI can show both the same way.
//!
//! Before the first write the EC's own limit is stored (`charge-restore.json`). When fw-ams
//! stops managing the limit, or on a reset, that value goes back to the EC.

use crate::settings::BatterySettings;
use fw_ams_i18n::tr;
use crate::store;
use fw_ams_core::model::Snapshot;
use fw_ams_core::Collector;
use fw_ams_tuner::{now_ms, ParamStatus};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use ts_rs::TS;

/// When the EC reports another limit than the one sent (it may reset it, e.g. around standby),
/// the limit is written again, at most this often
const REWRITE_EVERY: Duration = Duration::from_secs(60);

/// "Charge to 100 % once" ends at this state of charge, the limit is then written again
const FULL_PERCENT: f32 = 99.0;
/// ... or after this long, so a battery that never reports 100 % does not stay unlimited
const FULL_ONCE_MAX: Duration = Duration::from_secs(12 * 3600);
/// While charging to 100 % once the override is sent again this often, in case something else
/// (another tool reading the limit, the EC itself) dropped it
const OVERRIDE_EVERY: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChargeParam {
    pub desired: Option<f32>,
    pub sent: Option<f32>,
    pub actual: Option<f32>,
    pub status: ParamStatus,
    pub error: Option<String>,
}

impl ChargeParam {
    fn new() -> Self {
        Self {
            desired: None,
            sent: None,
            actual: None,
            status: ParamStatus::Default,
            error: None,
        }
    }

    fn untrack(&mut self) {
        self.sent = None;
        self.status = ParamStatus::Default;
        self.error = None;
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChargeControl {
    /// EC reachable for writes
    pub available: bool,
    pub max: ChargeParam,
    pub min: ChargeParam,
    /// Charge current limit, mA
    pub current: ChargeParam,
    pub design_mah: Option<u32>,
    /// Unix ms of the last "charge to 100 % once"
    #[ts(type = "number | null")]
    pub full_once_ms: Option<u64>,
    /// "Charge to 100 % once" is running: the limit is not written until the battery is full
    pub full_once_active: bool,
    /// Upper limit the EC had before fw-ams changed it (restored when management stops)
    pub original_max: Option<u8>,
}

/// What the EC had before fw-ams wrote to it
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Original {
    /// (min %, max %)
    charge_limit: Option<(u8, u8)>,
}

pub struct ChargeController {
    mock: bool,
    store: Option<PathBuf>,
    original: Original,
    view: ChargeControl,
    sent_limit: Option<(u8, u8)>,
    last_limit_write: Option<Instant>,
    /// `Some(None)` = limit removed
    sent_current: Option<Option<u32>>,
    last_ac: Option<bool>,
    last_ec: bool,
    /// Restoring the original failed; retried after reconnect or replug
    restore_failed: bool,
    /// "Charge to 100 % once" is running. Writing or reading the limit clears the EC's
    /// override flag, so neither happens meanwhile.
    full_once: Option<FullOnce>,
    /// Last limit the EC reported, kept for the time the limit must not be read
    last_ec_limit: Option<(u8, u8)>,
    /// The override ended while fw-ams does not manage the limit: write the EC's own limit
    /// once, which ends the override
    clear_override: Option<(u8, u8)>,
    /// Charge limit writes (Set), for tests
    #[cfg(test)]
    limit_writes: u32,
    /// Override commands, for tests
    #[cfg(test)]
    override_writes: u32,
}

#[derive(Debug, Clone, Copy)]
struct FullOnce {
    since: Instant,
    /// Limit setting when it started; a change ends "charge to 100 % once"
    setting: Option<(u8, u8)>,
    /// The EC's limit, reported instead of reading it
    held: (u8, u8),
    last_override: Instant,
}

impl ChargeController {
    pub fn new(mock: bool, store: Option<PathBuf>) -> Self {
        let original: Original = store.as_deref().map(store::load).unwrap_or_default();
        Self {
            mock,
            store,
            view: ChargeControl {
                available: mock,
                max: ChargeParam::new(),
                min: ChargeParam::new(),
                current: ChargeParam::new(),
                design_mah: None,
                full_once_ms: None,
                full_once_active: false,
                original_max: original.charge_limit.map(|l| l.1),
            },
            original,
            sent_limit: None,
            last_limit_write: None,
            sent_current: None,
            last_ac: None,
            last_ec: false,
            restore_failed: false,
            full_once: None,
            last_ec_limit: None,
            clear_override: None,
            #[cfg(test)]
            limit_writes: 0,
            #[cfg(test)]
            override_writes: 0,
        }
    }

    /// Limit the collector reports instead of reading it from the EC, see
    /// [`Collector::hold_charge_limit`]
    pub fn limit_hold(&self) -> Option<(u8, u8)> {
        self.full_once.map(|f| f.held)
    }

    pub fn view(&self) -> ChargeControl {
        self.view.clone()
    }

    fn set_original(&mut self, limit: Option<(u8, u8)>) {
        self.original.charge_limit = limit;
        self.view.original_max = limit.map(|l| l.1);
        if let Some(path) = &self.store {
            let r = match limit {
                Some(_) => store::save(path, &self.original),
                None => store::remove(path),
            };
            if let Err(e) = r {
                log::warn!("charge restore file: {e}");
            }
        }
    }

    /// Write everything again on the next [`ChargeController::sync`], e.g. after standby:
    /// the EC may have dropped the charge current limit or reset the charge limit meanwhile.
    pub fn resync(&mut self) {
        self.sent_limit = None;
        self.sent_current = None;
        self.restore_failed = false;
    }

    fn current_ma(cfg: &BatterySettings, design_mah: Option<u32>) -> Option<u32> {
        (cfg.charge_rate > 0.0)
            .then(|| design_mah.map(|d| (cfg.charge_rate * d as f32).round() as u32))
            .flatten()
    }

    /// Called after every snapshot. Writes when the settings differ from what was sent, after
    /// the EC (re)appeared, and when the charger gets plugged in (the EC may reset values).
    pub fn sync(&mut self, collector: Option<&Collector>, s: &Snapshot, cfg: &BatterySettings) {
        let ec = collector.and_then(|c| c.ec());
        let ec_ok = self.mock || ec.is_some();
        let ac = s.charger.ac_present;
        let replug = self.last_ac == Some(false) && ac;
        let reconnect = ec_ok && !self.last_ec;
        if replug || reconnect {
            self.sent_limit = None;
            self.sent_current = None;
            self.restore_failed = false;
        }
        self.last_ac = Some(ac);
        self.last_ec = ec_ok;
        self.view.available = ec_ok;
        self.view.design_mah = s.battery.as_ref().and_then(|b| b.design_mah);
        let b = s.battery.as_ref();
        let ec_limit = if self.mock {
            Some(self.sent_limit.unwrap_or((0, 80)))
        } else {
            b.and_then(|b| b.charge_limit_percent.map(|max| (b.charge_limit_min_percent.unwrap_or(0), max)))
        };

        // Charge limit
        let want_limit = cfg.manage_charge_limit.then_some((cfg.charge_min, cfg.charge_max));
        if self.full_once.is_none() && ec_limit.is_some() {
            self.last_ec_limit = ec_limit;
        }
        self.end_full_once_when_done(b.map(|b| b.soc_percent), want_limit);
        self.view.max.desired = want_limit.map(|l| l.1 as f32);
        self.view.min.desired = want_limit.map(|l| l.0 as f32);
        if let Some(fo) = self.full_once {
            // Charging to 100 % once: a write (replug, standby, reconnect) would clear the
            // override, so send the override again instead, and now and then for safety
            let due = self.sent_limit.is_none() || fo.last_override.elapsed() >= OVERRIDE_EVERY;
            if ec_ok && due {
                let r = match ec {
                    Some(ec) => ec.charge_limit_override(fo.held),
                    None => Ok(()),
                };
                if let Err(e) = &r {
                    log::warn!("charge limit override: {e}");
                }
                #[cfg(test)]
                {
                    self.override_writes += 1;
                }
                self.sent_limit = Some(want_limit.unwrap_or(fo.held));
                self.last_limit_write = Some(Instant::now());
                if let Some(f) = self.full_once.as_mut() {
                    f.last_override = Instant::now();
                }
            }
        } else if let Some((min, max)) = want_limit {
            // The EC holds another upper limit than sent: it was reset behind our back
            let drifted = self.sent_limit.is_some_and(|(_, sent)| ec_limit.is_some_and(|(_, own)| own != sent))
                && self.last_limit_write.is_none_or(|t| t.elapsed() >= REWRITE_EVERY);
            if drifted {
                log::info!("EC reports charge limit {:?}, writing {max} % again", ec_limit.map(|l| l.1));
                self.sent_limit = None;
            }
            if ec_ok && self.sent_limit != Some((min, max)) {
                // Remember the EC's own value once, before fw-ams changes it
                if self.original.charge_limit.is_none() {
                    if let Some(own) = ec_limit.filter(|l| *l != (min, max)) {
                        self.set_original(Some(own));
                    }
                }
                let r = match ec {
                    Some(ec) => ec.set_charge_limit(min, max),
                    None => Ok(()),
                };
                self.sent_limit = Some((min, max));
                self.last_limit_write = Some(Instant::now());
                // Any write ends a leftover override as well
                self.clear_override = None;
                #[cfg(test)]
                {
                    self.limit_writes += 1;
                }
                for (p, v) in [(&mut self.view.max, max), (&mut self.view.min, min)] {
                    p.sent = Some(v as f32);
                    p.error = r.as_ref().err().cloned();
                    p.status = if r.is_ok() { ParamStatus::Pending } else { ParamStatus::Rejected };
                }
                match &r {
                    Ok(()) => log::info!("charge limit set to {min}..{max} % ({})", now_ms()),
                    Err(e) => log::warn!("charge limit: {e}"),
                }
            }
        } else {
            if self.sent_limit.take().is_some() {
                self.view.max.untrack();
                self.view.min.untrack();
            }
            if let Some((min, max)) = self.clear_override.filter(|_| ec_ok) {
                let r = match ec {
                    Some(ec) => ec.set_charge_limit(min, max),
                    None => Ok(()),
                };
                #[cfg(test)]
                {
                    self.limit_writes += 1;
                }
                match r {
                    Ok(()) => log::info!("charge override ended, EC limit {min}..{max} % written again"),
                    Err(e) => log::warn!("ending the charge override: {e}"),
                }
                self.clear_override = None;
            }
            // Management is off: give the EC its own value back
            if let Some((min, max)) = self.original.charge_limit.filter(|_| ec_ok && !self.restore_failed) {
                let r = match ec {
                    Some(ec) => ec.set_charge_limit(min, max),
                    None => Ok(()),
                };
                match r {
                    Ok(()) => {
                        log::info!("charge limit restored to {min}..{max} %");
                        self.set_original(None);
                    }
                    Err(e) => {
                        log::warn!("charge limit restore: {e}");
                        self.restore_failed = true;
                        self.view.max.error = Some(tr!(
                            "Ursprüngliches Limit nicht wiederhergestellt: {e}",
                            "Original limit not restored: {e}"
                        ));
                    }
                }
            }
        }
        let actual = if self.mock { Some(self.sent_limit.unwrap_or((0, 80))) } else { ec_limit };
        Self::judge(&mut self.view.max, actual.map(|l| f32::from(l.1)));
        Self::judge(&mut self.view.min, actual.map(|l| f32::from(l.0)));

        // Charge current
        let want_current = Self::current_ma(cfg, self.view.design_mah);
        self.view.current.desired = want_current.map(|c| c as f32);
        let need_write = match (self.sent_current, want_current) {
            (None, None) => false,
            (Some(sent), want) => sent != want,
            (None, Some(_)) => true,
        };
        if ec_ok && need_write {
            let r = match ec {
                Some(ec) => ec.set_charge_current_limit(want_current),
                None => Ok(()),
            };
            self.sent_current = want_current.map(Some);
            let p = &mut self.view.current;
            p.sent = want_current.map(|c| c as f32);
            p.error = r.as_ref().err().cloned();
            p.status = match (&r, want_current) {
                (Err(_), _) => ParamStatus::Rejected,
                (Ok(()), Some(_)) => ParamStatus::Unverified,
                (Ok(()), None) => ParamStatus::Default,
            };
        }
        if !ec_ok {
            for p in [&mut self.view.max, &mut self.view.min, &mut self.view.current] {
                if p.desired.is_some() && p.sent.is_none() {
                    p.status = ParamStatus::Pending;
                }
            }
        }
    }

    fn judge(p: &mut ChargeParam, actual: Option<f32>) {
        p.actual = actual;
        if p.status == ParamStatus::Rejected {
            return;
        }
        match (p.sent, actual) {
            (Some(s), Some(a)) if (s - a).abs() < 0.5 => {
                p.status = ParamStatus::Applied;
                p.error = None;
            }
            (Some(_), Some(a)) => {
                p.status = ParamStatus::Limited;
                p.error = Some(tr!("EC meldet {a:.0} %", "EC reports {a:.0} %"));
            }
            (Some(_), None) => p.status = ParamStatus::Unverified,
            (None, _) => p.status = ParamStatus::Default,
        }
    }

    pub fn full_once(&mut self, collector: Option<&Collector>) -> Result<(), String> {
        let held = self.last_ec_limit.or(self.sent_limit).unwrap_or((0, 100));
        if !self.mock {
            collector
                .and_then(|c| c.ec())
                .ok_or_else(|| tr!("Kein EC-Zugriff", "No EC access"))?
                .charge_limit_override(held)?;
        }
        log::info!("charge to 100 % once (limit {}..{} %)", held.0, held.1);
        let now = Instant::now();
        self.full_once = Some(FullOnce {
            since: now,
            setting: self.sent_limit,
            held,
            last_override: now,
        });
        self.clear_override = None;
        self.view.full_once_ms = Some(now_ms());
        self.view.full_once_active = true;
        Ok(())
    }

    /// The user stops "charge to 100 % once"; the limit applies again on the next sync
    pub fn cancel_full_once(&mut self) {
        if self.full_once.is_some() {
            log::info!("charge to 100 % once cancelled");
            self.end_full_once();
        }
    }

    /// Ends "charge to 100 % once" when the battery is full, it ran too long, or the limit
    /// setting changed; the next write then sets the normal limit again
    fn end_full_once_when_done(&mut self, soc: Option<f32>, want_limit: Option<(u8, u8)>) {
        let Some(fo) = self.full_once else { return };
        let full = soc.is_some_and(|p| p >= FULL_PERCENT);
        let expired = fo.since.elapsed() >= FULL_ONCE_MAX;
        let changed = want_limit != fo.setting;
        if full || expired || changed {
            log::info!("charge to 100 % once ended (full: {full}, expired: {expired}, limit changed: {changed})");
            self.end_full_once();
        }
    }

    /// Writing the limit ends the override: a managed limit is written by the next sync
    /// anyway, otherwise the EC's own limit is written once
    fn end_full_once(&mut self) {
        if let Some(fo) = self.full_once.take() {
            self.clear_override = Some(fo.held);
        }
        self.view.full_once_active = false;
        self.sent_limit = None;
    }

    /// Undo everything fw-ams wrote: the original charge limit goes back and the charge
    /// current limit is removed (the EC may still hold one from an earlier run). Call after
    /// the battery settings were reset, so the next `sync` does not write again.
    pub fn restore(&mut self, collector: Option<&Collector>) -> Result<String, String> {
        let ec = collector.and_then(|c| c.ec());
        if !self.mock && ec.is_none() {
            return Err(tr!(
                "Kein EC-Zugriff – das Ladelimit gilt bis zur nächsten Änderung im BIOS.",
                "No EC access – the charge limit stays until it is changed in the BIOS."
            ));
        }
        let mut done = vec![];
        match self.original.charge_limit {
            Some((min, max)) => {
                if let Some(ec) = ec {
                    ec.set_charge_limit(min, max)?;
                }
                self.set_original(None);
                done.push(tr!("Ladelimit auf {max} % zurückgesetzt", "Charge limit reset to {max} %"));
            }
            None => done.push(tr!("Ladelimit war unverändert", "Charge limit was unchanged")),
        }
        if let Some(ec) = ec {
            ec.set_charge_current_limit(None)?;
        }
        done.push(tr!("Ladestrom ohne Limit", "Charge current unlimited"));
        self.sent_limit = None;
        self.sent_current = None;
        self.full_once = None;
        self.clear_override = None;
        self.view.full_once_active = false;
        for p in [&mut self.view.max, &mut self.view.min, &mut self.view.current] {
            p.desired = None;
            p.untrack();
        }
        Ok(done.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fw_ams_core::mock;

    fn managed(max: u8) -> BatterySettings {
        BatterySettings {
            manage_charge_limit: true,
            charge_max: max,
            charge_rate: 0.5,
            ..Default::default()
        }
    }

    #[test]
    fn mock_applies_and_reads_back() {
        let mut c = ChargeController::new(true, None);
        c.sync(None, &mock::snapshot(), &managed(70));
        let v = c.view();
        assert_eq!(v.max.sent, Some(70.0));
        assert_eq!(v.max.status, ParamStatus::Applied);
        assert_eq!(v.current.sent, Some(1958.0));
        assert_eq!(v.current.status, ParamStatus::Unverified);
        // The mock EC had 80 % before
        assert_eq!(v.original_max, Some(80));

        let off = BatterySettings::default();
        c.sync(None, &mock::snapshot(), &off);
        let v = c.view();
        assert_eq!(v.max.status, ParamStatus::Default);
        assert_eq!(v.current.sent, None);
        assert_eq!(v.original_max, None);
    }

    #[test]
    fn resync_writes_again() {
        let mut c = ChargeController::new(true, None);
        c.sync(None, &mock::snapshot(), &managed(70));
        assert_eq!(c.sent_limit, Some((0, 70)));
        c.resync();
        assert_eq!((c.sent_limit, c.sent_current), (None, None));
        c.sync(None, &mock::snapshot(), &managed(70));
        assert_eq!(c.sent_limit, Some((0, 70)));
        assert_eq!(c.view().max.status, ParamStatus::Applied);
    }

    #[test]
    fn limit_reset_by_the_ec_is_written_again() {
        // Real EC path, but no EC in the test: a due rewrite shows up as `sent_limit == None`
        let mut c = ChargeController::new(false, None);
        let mut s = mock::snapshot();
        s.battery.as_mut().unwrap().charge_limit_percent = Some(100);
        c.sent_limit = Some((0, 70));
        // Just written: give the EC time before writing again
        c.last_limit_write = Some(Instant::now());
        c.sync(None, &s, &managed(70));
        assert_eq!(c.sent_limit, Some((0, 70)));
        // A minute later the EC still reports 100 %: write again
        c.last_limit_write = Instant::now().checked_sub(REWRITE_EVERY);
        c.sync(None, &s, &managed(70));
        assert_eq!(c.sent_limit, None);
    }

    #[test]
    fn full_once_is_not_undone_by_replug_or_standby() {
        let mut c = ChargeController::new(true, None);
        let mut s = mock::snapshot();
        s.battery.as_mut().unwrap().soc_percent = 80.0;
        c.sync(None, &s, &managed(80));
        assert_eq!(c.limit_writes, 1);
        c.full_once(None).unwrap();

        // Unplug and plug the charger, then wake from standby: the override is sent again,
        // the limit itself (which would clear the override) is not
        s.charger.ac_present = false;
        c.sync(None, &s, &managed(80));
        s.charger.ac_present = true;
        c.sync(None, &s, &managed(80));
        c.resync();
        c.sync(None, &s, &managed(80));
        assert!(c.view().full_once_active);
        assert_eq!(c.limit_writes, 1);
        assert_eq!(c.sent_limit, Some((0, 80)));

        // Full: the limit applies again
        s.battery.as_mut().unwrap().soc_percent = 99.5;
        c.sync(None, &s, &managed(80));
        assert!(!c.view().full_once_active);
        assert_eq!(c.limit_writes, 2);
    }

    #[test]
    fn full_once_holds_the_limit_instead_of_reading_it() {
        // Reading the limit from the EC drops the override (#5): the collector must report
        // the held value as long as "charge to 100 % once" runs
        let mut c = ChargeController::new(true, None);
        c.sync(None, &mock::snapshot(), &managed(80));
        assert_eq!(c.limit_hold(), None);
        c.full_once(None).unwrap();
        assert_eq!(c.limit_hold(), Some((0, 80)));
        c.cancel_full_once();
        assert_eq!(c.limit_hold(), None);
    }

    #[test]
    fn override_is_sent_again_now_and_then() {
        let mut c = ChargeController::new(true, None);
        c.sync(None, &mock::snapshot(), &managed(80));
        c.full_once(None).unwrap();
        c.sync(None, &mock::snapshot(), &managed(80));
        c.sync(None, &mock::snapshot(), &managed(80));
        assert_eq!(c.override_writes, 0, "full_once() itself sent it");
        c.full_once.as_mut().unwrap().last_override = Instant::now().checked_sub(OVERRIDE_EVERY).unwrap();
        c.sync(None, &mock::snapshot(), &managed(80));
        assert_eq!(c.override_writes, 1);
        assert_eq!(c.limit_writes, 1, "never the limit itself");
    }

    #[test]
    fn cancel_writes_the_limit_again() {
        let mut c = ChargeController::new(true, None);
        c.sync(None, &mock::snapshot(), &managed(80));
        c.full_once(None).unwrap();
        c.sync(None, &mock::snapshot(), &managed(80));
        c.cancel_full_once();
        assert!(!c.view().full_once_active);
        c.sync(None, &mock::snapshot(), &managed(80));
        assert_eq!(c.limit_writes, 2);
        // The managed write also ended the override, nothing is left to clear
        assert_eq!(c.clear_override, None);
    }

    #[test]
    fn unmanaged_limit_is_written_once_to_end_the_override() {
        let off = BatterySettings::default();
        let mut c = ChargeController::new(true, None);
        c.sync(None, &mock::snapshot(), &off);
        c.full_once(None).unwrap();
        assert_eq!(c.limit_hold(), Some((0, 80)), "EC's own limit");
        c.sync(None, &mock::snapshot(), &off);
        assert_eq!(c.limit_writes, 0);
        c.cancel_full_once();
        c.sync(None, &mock::snapshot(), &off);
        c.sync(None, &mock::snapshot(), &off);
        assert_eq!(c.limit_writes, 1);
    }

    #[test]
    fn full_once_ends_when_the_limit_setting_changes() {
        let mut c = ChargeController::new(true, None);
        c.sync(None, &mock::snapshot(), &managed(80));
        c.full_once(None).unwrap();
        c.sync(None, &mock::snapshot(), &managed(80));
        assert!(c.view().full_once_active);
        c.sync(None, &mock::snapshot(), &managed(70));
        assert!(!c.view().full_once_active);
        assert_eq!(c.sent_limit, Some((0, 70)));
    }

    #[test]
    fn original_limit_is_persisted_and_restored() {
        let path = std::env::temp_dir().join(format!("fw-ams-charge-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut c = ChargeController::new(true, Some(path.clone()));
        c.sync(None, &mock::snapshot(), &managed(60));
        drop(c);

        // App restart: the original is still known
        let mut c = ChargeController::new(true, Some(path.clone()));
        assert_eq!(c.view().original_max, Some(80));
        assert_eq!(c.restore(None).unwrap(), "Ladelimit auf 80 % zurückgesetzt, Ladestrom ohne Limit");
        assert!(!path.exists());
        assert_eq!(c.view().current.desired, None);
    }
}
