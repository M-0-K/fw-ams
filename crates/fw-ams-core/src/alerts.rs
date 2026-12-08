//! Notification rules with hysteresis, so each condition fires once until it clears.

use crate::model::{CardKind, ChargeState, PowerRole, Snapshot};
use fw_ams_i18n::tr;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct AlertSettings {
    pub battery_low: bool,
    pub battery_low_percent: u8,
    /// Second, more urgent level below `battery_low_percent`
    pub battery_critical: bool,
    pub battery_critical_percent: u8,
    pub charge_limit_reached: bool,
    pub weak_charger: bool,
    pub weak_charger_watts: u32,
    pub throttling: bool,
    pub high_temp: bool,
    pub high_temp_celsius: u8,
    pub card_changes: bool,
}

impl Default for AlertSettings {
    fn default() -> Self {
        Self {
            battery_low: true,
            battery_low_percent: 20,
            battery_critical: true,
            battery_critical_percent: 10,
            charge_limit_reached: true,
            weak_charger: true,
            weak_charger_watts: 45,
            throttling: true,
            high_temp: true,
            high_temp_celsius: 95,
            card_changes: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alert {
    pub title: String,
    pub body: String,
}

/// Re-arm margins
const SOC_HYSTERESIS: f32 = 5.0;
const TEMP_HYSTERESIS: f32 = 5.0;
/// Battery warnings need this many readings in a row below the level: a single misread (e.g.
/// 0 % right after standby, which the battery filter cannot compare) must not alert (#6)
const BATTERY_CONFIRM: u32 = 2;

#[derive(Debug, Default)]
pub struct AlertState {
    battery_low_fired: bool,
    battery_critical_fired: bool,
    /// Readings in a row below the low / critical level
    battery_low_seen: u32,
    battery_critical_seen: u32,
    limit_fired: bool,
    weak_charger_fired: bool,
    throttle_fired: bool,
    temp_fired: bool,
    last_cards: Option<Vec<CardKind>>,
}

impl AlertState {
    pub fn evaluate(&mut self, s: &Snapshot, cfg: &AlertSettings) -> Vec<Alert> {
        let mut out = vec![];
        let mut alert = |title: String, body: String| out.push(Alert { title, body });

        if let Some(b) = &s.battery {
            let discharging = b.state == ChargeState::Discharging;
            let rearm = |level: f32| b.soc_percent > level + SOC_HYSTERESIS || b.state == ChargeState::Charging;

            // The critical level wins: crossing both at once only shows the critical alert
            let critical = cfg.battery_critical_percent as f32;
            let critical_now = confirm(&mut self.battery_critical_seen, discharging && b.soc_percent <= critical);
            if critical_now {
                if !self.battery_critical_fired && cfg.battery_critical {
                    alert(
                        tr!("Akku kritisch", "Battery critical"),
                        tr!(
                            "Nur noch {:.0} % – jetzt Netzteil anschließen!",
                            "Only {:.0} % left – plug in the charger now!",
                            b.soc_percent
                        ),
                    );
                }
                self.battery_critical_fired = true;
            } else if rearm(critical) {
                self.battery_critical_fired = false;
            }

            let low = cfg.battery_low_percent as f32;
            if confirm(&mut self.battery_low_seen, discharging && b.soc_percent <= low) {
                if !self.battery_low_fired && cfg.battery_low && !(critical_now && cfg.battery_critical) {
                    alert(
                        tr!("Akku fast leer", "Battery low"),
                        tr!(
                            "Noch {:.0} % – Netzteil anschließen.",
                            "{:.0} % left – plug in the charger.",
                            b.soc_percent
                        ),
                    );
                }
                self.battery_low_fired = true;
            } else if rearm(low) {
                self.battery_low_fired = false;
            }

            if let Some(limit) = b.charge_limit_percent.filter(|l| *l < 100) {
                let limit = limit as f32;
                if b.state == ChargeState::Idle && s.charger.ac_present && b.soc_percent >= limit - 1.0 {
                    if !self.limit_fired && cfg.charge_limit_reached {
                        alert(
                            tr!("Ladelimit erreicht", "Charge limit reached"),
                            tr!(
                                "Akku bei {:.0} % – Ladung pausiert.",
                                "Battery at {:.0} % – charging paused.",
                                b.soc_percent
                            ),
                        );
                    }
                    self.limit_fired = true;
                } else if b.soc_percent < limit - SOC_HYSTERESIS {
                    self.limit_fired = false;
                }
            }
        }

        let charger = s.ports.iter().find(|p| p.power_role == PowerRole::Sink);
        match charger {
            Some(p) if p.power_w > 0.0 && p.power_w < cfg.weak_charger_watts as f32 => {
                if !self.weak_charger_fired && cfg.weak_charger {
                    alert(
                        tr!("Schwaches Ladegerät", "Weak charger"),
                        tr!(
                            "{} liefert nur {:.0} W ({:.0} V × {:.2} A).",
                            "{} delivers only {:.0} W ({:.0} V × {:.2} A).",
                            p.location.label,
                            p.power_w,
                            p.voltage_v,
                            p.current_a
                        ),
                    );
                }
                self.weak_charger_fired = true;
            }
            Some(_) => {}
            None => self.weak_charger_fired = false,
        }

        if let Some(t) = &s.thermal {
            let throttled = t.throttle.is_some_and(|t| t.soft || t.hard);
            if throttled {
                if !self.throttle_fired && cfg.throttling {
                    let hard = t.throttle.is_some_and(|t| t.hard);
                    alert(
                        tr!("CPU wird gedrosselt", "CPU is throttled"),
                        if hard {
                            tr!("Harte Drosselung (PROCHOT) aktiv.", "Hard throttling (PROCHOT) active.")
                        } else {
                            tr!("Leistungsbegrenzung durch den EC aktiv.", "Power limit by the EC active.")
                        },
                    );
                }
                self.throttle_fired = true;
            } else {
                self.throttle_fired = false;
            }

            let limit = cfg.high_temp_celsius as f32;
            let hottest = t
                .sensors
                .iter()
                .filter_map(|s| s.celsius.map(|c| (s, c)))
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((sensor, c)) = hottest {
                if c >= limit {
                    if !self.temp_fired && cfg.high_temp {
                        alert(tr!("Hohe Temperatur", "High temperature"), format!("{}: {:.0} °C", sensor.label, c));
                    }
                    self.temp_fired = true;
                } else if c < limit - TEMP_HYSTERESIS {
                    self.temp_fired = false;
                }
            }
        }

        let cards: Vec<CardKind> = s.slots.iter().map(|s| s.card.kind).collect();
        if let Some(prev) = &self.last_cards {
            if cfg.card_changes && prev.len() == cards.len() {
                for ((slot, old), new) in s.slots.iter().zip(prev).zip(&cards) {
                    if old != new {
                        alert(
                            tr!("Expansion Card geändert", "Expansion card changed"),
                            format!("Slot {} ({}): {}", slot.number, slot.location.label, slot.card.name),
                        );
                    }
                }
            }
        }
        self.last_cards = Some(cards);

        out
    }
}

/// Counts readings in a row that meet `cond`; true once there are enough
fn confirm(seen: &mut u32, cond: bool) -> bool {
    *seen = if cond { seen.saturating_add(1) } else { 0 };
    *seen >= BATTERY_CONFIRM
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock;
    use crate::model::ChargeState;

    #[test]
    fn battery_low_fires_once_and_rearms() {
        let cfg = AlertSettings::default();
        let mut st = AlertState::default();
        let mut s = mock::snapshot();
        let b = s.battery.as_mut().unwrap();
        b.state = ChargeState::Discharging;
        b.soc_percent = 19.0;
        assert!(st.evaluate(&s, &cfg).is_empty(), "first reading below the level");
        assert_eq!(st.evaluate(&s, &cfg).len(), 1);
        assert!(st.evaluate(&s, &cfg).is_empty());

        s.battery.as_mut().unwrap().soc_percent = 17.0;
        assert!(st.evaluate(&s, &cfg).is_empty());

        s.battery.as_mut().unwrap().soc_percent = 30.0;
        st.evaluate(&s, &cfg);
        s.battery.as_mut().unwrap().soc_percent = 19.0;
        st.evaluate(&s, &cfg);
        assert_eq!(st.evaluate(&s, &cfg).len(), 1);
    }

    #[test]
    fn battery_critical_follows_low() {
        let cfg = AlertSettings::default();
        let mut st = AlertState::default();
        let mut s = mock::snapshot();
        let b = s.battery.as_mut().unwrap();
        b.state = ChargeState::Discharging;
        b.soc_percent = 18.0;
        st.evaluate(&s, &cfg);
        assert_eq!(st.evaluate(&s, &cfg)[0].title, "Akku fast leer");

        s.battery.as_mut().unwrap().soc_percent = 9.0;
        assert!(st.evaluate(&s, &cfg).is_empty());
        let alerts = st.evaluate(&s, &cfg);
        assert_eq!(alerts.len(), 1);
        assert_eq!(alerts[0].title, "Akku kritisch");
        assert!(st.evaluate(&s, &cfg).is_empty());
    }

    #[test]
    fn battery_critical_alone_when_both_crossed() {
        let cfg = AlertSettings::default();
        let mut st = AlertState::default();
        let mut s = mock::snapshot();
        let b = s.battery.as_mut().unwrap();
        b.state = ChargeState::Discharging;
        b.soc_percent = 5.0;
        st.evaluate(&s, &cfg);
        let alerts = st.evaluate(&s, &cfg);
        assert_eq!(alerts.len(), 1);
        assert_eq!(alerts[0].title, "Akku kritisch");
    }

    #[test]
    fn single_misread_does_not_alert() {
        // #6: one reading of 0 % while the battery is at 60 % (e.g. right after standby)
        let cfg = AlertSettings::default();
        let mut st = AlertState::default();
        let mut s = mock::snapshot();
        let b = s.battery.as_mut().unwrap();
        b.state = ChargeState::Discharging;
        for soc in [60.0, 0.0, 60.0, 0.0, 59.0] {
            s.battery.as_mut().unwrap().soc_percent = soc;
            assert!(st.evaluate(&s, &cfg).is_empty(), "{soc} %");
        }
    }

    #[test]
    fn charge_limit_reached() {
        let cfg = AlertSettings::default();
        let mut st = AlertState::default();
        let mut s = mock::snapshot();
        let b = s.battery.as_mut().unwrap();
        b.state = ChargeState::Idle;
        b.soc_percent = 80.0;
        let alerts = st.evaluate(&s, &cfg);
        assert_eq!(alerts.len(), 1);
        assert_eq!(alerts[0].title, "Ladelimit erreicht");
    }

    #[test]
    fn weak_charger_and_card_change() {
        let cfg = AlertSettings {
            weak_charger_watts: 100,
            card_changes: true,
            ..Default::default()
        };
        let mut st = AlertState::default();
        let mut s = mock::snapshot();
        let first = st.evaluate(&s, &cfg);
        assert!(first.iter().any(|a| a.title == "Schwaches Ladegerät"));

        s.slots[3].card.kind = CardKind::EmptyOrPassive;
        let second = st.evaluate(&s, &cfg);
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].title, "Expansion Card geändert");
    }

    #[test]
    fn alerts_in_english() {
        let cfg = AlertSettings::default();
        let mut st = AlertState::default();
        let mut s = mock::snapshot();
        let b = s.battery.as_mut().unwrap();
        b.state = ChargeState::Discharging;
        b.soc_percent = 5.0;
        st.evaluate(&s, &cfg);
        let alerts = fw_ams_i18n::with_lang(fw_ams_i18n::Lang::En, || st.evaluate(&s, &cfg));
        assert_eq!(alerts[0].title, "Battery critical");
        assert_eq!(alerts[0].body, "Only 5 % left – plug in the charger now!");
    }

    #[test]
    fn mock_snapshot_is_quiet_with_defaults() {
        let mut st = AlertState::default();
        assert!(st.evaluate(&mock::snapshot(), &AlertSettings::default()).is_empty());
    }
}
