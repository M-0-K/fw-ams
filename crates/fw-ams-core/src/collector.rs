//! Builds a [`Snapshot`] from all available sources.
//!
//! The mapping functions (`build_*`) are pure so they can be tested with recorded raw data.

use crate::cards::{detect, slots};
use crate::model::*;
use crate::source::ec::{
    self, EcSource, RawPdPower, RawPdState, RawPower, RawTemp, RawThermal, RawVersions, SmbiosInfo,
};
use crate::source::{os_info, usb};
use fw_ams_i18n::tr;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Polls in a row without any EC answer before the EC counts as lost (e.g. after standby)
const EC_LOST_AFTER: u32 = 3;

/// A state of charge that moves more than this between two polls is a misread
/// (the EC or OS sometimes reports 0 mAh for a moment), see [`BatteryFilter`]
const SOC_JUMP: f32 = 15.0;
/// Misreads in a row that are replaced by the last good reading; after that the new value counts
const GLITCHES_MAX: u32 = 3;
/// Readings further apart than this are not compared (standby, hibernation)
const GLITCH_WINDOW: Duration = Duration::from_secs(30);

/// Drops single implausible battery readings, e.g. 0 % for one poll while the battery is at
/// 60 %, which raised a false "battery critical" notification (#6)
#[derive(Debug, Default)]
pub struct BatteryFilter {
    last: Option<(Battery, Instant)>,
    glitches: u32,
}

impl BatteryFilter {
    pub fn filter(&mut self, new: Option<Battery>) -> Option<Battery> {
        self.filter_at(new, Instant::now())
    }

    fn filter_at(&mut self, new: Option<Battery>, now: Instant) -> Option<Battery> {
        let recent = self
            .last
            .as_ref()
            .filter(|(_, t)| now.saturating_duration_since(*t) < GLITCH_WINDOW)
            .map(|(b, _)| b.clone());
        let implausible = match (&new, &recent) {
            // Battery missing for a moment
            (None, Some(_)) => true,
            (Some(new), Some(prev)) => {
                new.full_mah == Some(0) || (new.soc_percent - prev.soc_percent).abs() > SOC_JUMP
            }
            (_, None) => false,
        };
        if implausible && self.glitch() {
            match &new {
                Some(b) => log::warn!(
                    "ignoring implausible battery reading: {:.0} % ({:?} of {:?} mAh)",
                    b.soc_percent,
                    b.remaining_mah,
                    b.full_mah
                ),
                None => log::warn!("battery missing for one reading, keeping the last one"),
            }
            return recent;
        }
        self.glitches = 0;
        self.last = new.clone().map(|b| (b, now));
        new
    }

    /// Counts a misread; `false` once there were too many in a row
    fn glitch(&mut self) -> bool {
        self.glitches += 1;
        self.glitches <= GLITCHES_MAX
    }
}

pub struct Collector {
    ec: Option<EcSource>,
    /// Consecutive snapshots in which the EC answered nothing
    ec_failures: u32,
    smbios: SmbiosInfo,
    versions: RawVersions,
    layout: Vec<slots::SlotDef>,
    os: Option<String>,
    battery_filter: BatteryFilter,
    /// See [`Collector::hold_charge_limit`]
    charge_hold: Option<(u8, u8)>,
}

impl Default for Collector {
    fn default() -> Self {
        Self::new()
    }
}

impl Collector {
    pub fn new() -> Self {
        let smbios = ec::read_smbios();
        let layout = slots::layout(smbios.model);
        let mut c = Self {
            ec: None,
            ec_failures: 0,
            smbios,
            versions: RawVersions::default(),
            layout,
            os: os_info::os_version(),
            battery_filter: BatteryFilter::default(),
            charge_hold: None,
        };
        c.retry_ec();
        c
    }

    /// While "charge to 100 % once" runs, report this limit instead of reading it: the EC
    /// reloads the limit from its battery-backed RAM on every read and thereby drops the
    /// override, so charging stopped within one poll (#5).
    pub fn hold_charge_limit(&mut self, hold: Option<(u8, u8)>) {
        self.charge_hold = hold;
    }

    pub fn ec_available(&self) -> bool {
        self.ec.is_some()
    }

    /// Direct EC access for write commands (charge limit, charge current)
    pub fn ec(&self) -> Option<&EcSource> {
        self.ec.as_ref()
    }

    /// Try to (re)open the EC, e.g. after the user installed the driver or udev rule, or
    /// after it stopped answering.
    pub fn retry_ec(&mut self) -> bool {
        if self.ec.is_none() {
            self.ec_failures = 0;
            self.ec = EcSource::open();
            if let Some(ec) = &self.ec {
                self.versions = ec.versions();
                log::info!("EC available: {:?}", self.versions.ec);
            }
        }
        self.ec.is_some()
    }

    /// Read everything. When the EC stops answering for [`EC_LOST_AFTER`] polls it is dropped,
    /// the snapshot falls back to OS values and [`Collector::retry_ec`] reopens it later.
    pub fn snapshot(&mut self) -> Snapshot {
        let mut s = self.read_snapshot();
        s.battery = self.battery_filter.filter(s.battery.take());
        // The slot layout is built once; labels follow the current language
        for l in s.slots.iter_mut().map(|x| &mut x.location).chain(s.ports.iter_mut().map(|p| &mut p.location)) {
            l.relabel();
        }
        s
    }

    fn read_snapshot(&mut self) -> Snapshot {
        let usb = usb::list();
        let model = self.smbios.model;
        let system = SystemInfo {
            model,
            product: self.smbios.product.clone(),
            bios_version: self.smbios.bios_version.clone(),
            ec_version: self.versions.ec.clone(),
            pd_versions: self.versions.pd.clone(),
            os: self.os.clone(),
            app_version: env!("CARGO_PKG_VERSION").into(),
        };

        let Some(ec) = &self.ec else {
            return self.fallback_snapshot(system, &usb);
        };

        let power = ec.power();
        // Reading the limit clears the EC's "charge to full once" override (#5)
        let limit = self.charge_hold.or_else(|| ec.charge_limit());
        if power.is_none() && limit.is_none() {
            self.ec_failures += 1;
            if self.ec_failures >= EC_LOST_AFTER {
                log::warn!("EC stopped answering, falling back to OS values until it is back");
                self.ec = None;
                return self.fallback_snapshot(system, &usb);
            }
        } else {
            self.ec_failures = 0;
        }
        let Some(ec) = &self.ec else {
            return self.fallback_snapshot(system, &usb);
        };
        let ports = build_ports(model, &ec.pd_states(), &ec.pd_power());
        let battery = power
            .as_ref()
            .and_then(|p| build_battery(p, limit, self.charge_hold.is_some()))
            .map(with_os_temperature);
        let charger = build_charger(power.as_ref().is_some_and(|p| p.ac_present), &ports);
        let thermal = ec.thermal().map(build_thermal);
        let slots = detect::detect(model, &self.layout, &ports, &usb);

        Snapshot {
            timestamp_ms: now_ms(),
            system,
            access: AccessStatus {
                is_framework: self.smbios.is_framework,
                ec: EcState::Ok,
                hint: None,
            },
            battery,
            charger,
            ports,
            thermal,
            slots,
        }
    }

    fn fallback_snapshot(&self, system: SystemInfo, usb: &[UsbDevice]) -> Snapshot {
        #[cfg(target_os = "linux")]
        let (battery, ac, thermal, hint) = {
            use crate::source::linux;
            let battery = linux::battery();
            let ac = linux::ac_online().unwrap_or(false);
            (battery, ac, linux::thermal(), linux::access_hint())
        };
        #[cfg(not(target_os = "linux"))]
        let (battery, ac, thermal, hint) = {
            let battery = crate::source::os_battery::battery();
            let ac = battery
                .as_ref()
                .is_some_and(|b| matches!(b.state, ChargeState::Charging | ChargeState::Idle));
            let hint = tr!(
                "Kein Zugriff auf den Framework-EC. Aktuelles BIOS und das Framework \
                 Driver Bundle (enthält den EC-Treiber) installieren – bis dahin werden \
                 nur Windows-Akkuwerte angezeigt.",
                "No access to the Framework EC. Install the latest BIOS and the Framework \
                 Driver Bundle (contains the EC driver) – until then only Windows battery \
                 values are shown."
            );
            (battery, ac, None::<Thermal>, hint)
        };

        let hint = if self.smbios.is_framework {
            hint
        } else {
            tr!(
                "Kein Framework-Gerät erkannt – nur allgemeine Akkuwerte verfügbar.",
                "No Framework device detected – only generic battery values available."
            )
        };

        Snapshot {
            timestamp_ms: now_ms(),
            system,
            access: AccessStatus {
                is_framework: self.smbios.is_framework,
                ec: EcState::Unavailable,
                hint: Some(hint),
            },
            battery,
            charger: Charger {
                ac_present: ac,
                ..Charger::default()
            },
            ports: vec![],
            thermal,
            slots: detect::detect(self.smbios.model, &self.layout, &[], usb),
        }
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// The EC does not expose the battery temperature; take it from the OS when available.
fn with_os_temperature(mut b: Battery) -> Battery {
    #[cfg(target_os = "linux")]
    let t = crate::source::linux::battery().and_then(|b| b.temperature_c);
    #[cfg(not(target_os = "linux"))]
    let t = crate::source::os_battery::battery().and_then(|b| b.temperature_c);
    b.temperature_c = t;
    b
}

/// `charge_limit` is (min %, max %) as reported by the EC. With `full_once` the EC charges past
/// the limit, so the time to full counts to 100 %.
pub fn build_battery(power: &RawPower, charge_limit: Option<(u8, u8)>, full_once: bool) -> Option<Battery> {
    let (limit_min, charge_limit) = (charge_limit.map(|l| l.0), charge_limit.map(|l| l.1));
    let b = power.battery.as_ref()?;
    let state = if b.charging {
        ChargeState::Charging
    } else if b.discharging {
        ChargeState::Discharging
    } else if power.ac_present {
        ChargeState::Idle
    } else {
        ChargeState::Unknown
    };
    let sign = match state {
        ChargeState::Discharging => -1.0,
        ChargeState::Charging => 1.0,
        _ => 0.0,
    };
    let voltage = b.voltage_mv as f32 / 1000.0;
    let current = sign * b.rate_ma as f32 / 1000.0;
    let soc = if b.full_mah > 0 {
        (100.0 * b.remaining_mah as f32 / b.full_mah as f32).min(100.0)
    } else {
        0.0
    };
    let minutes_remaining = match state {
        ChargeState::Discharging if b.rate_ma > 0 => {
            Some((b.remaining_mah as f32 / b.rate_ma as f32 * 60.0) as u32)
        }
        ChargeState::Charging if b.rate_ma > 0 => {
            let limit = if full_once { 100 } else { charge_limit.unwrap_or(100).min(100) };
            let target = b.full_mah * limit as u32 / 100;
            target
                .checked_sub(b.remaining_mah)
                .map(|missing| (missing as f32 / b.rate_ma as f32 * 60.0) as u32)
        }
        _ => None,
    };

    Some(Battery {
        soc_percent: soc,
        state,
        critical: b.critical,
        voltage_v: Some(voltage),
        current_a: Some(current),
        power_w: Some(voltage * current),
        remaining_mah: Some(b.remaining_mah),
        full_mah: Some(b.full_mah),
        design_mah: Some(b.design_mah),
        health_percent: (b.design_mah > 0)
            .then(|| 100.0 * b.full_mah as f32 / b.design_mah as f32),
        cycle_count: Some(b.cycle_count),
        charge_limit_percent: charge_limit,
        charge_limit_min_percent: limit_min,
        full_once,
        minutes_remaining,
        temperature_c: None,
        manufacturer: Some(b.manufacturer.clone()).filter(|s| !s.is_empty()),
        model: Some(b.model.clone()).filter(|s| !s.is_empty()),
        source: DataSource::Ec,
    })
}

pub fn build_ports(
    model: Model,
    states: &[Option<RawPdState>],
    powers: &[Option<RawPdPower>],
) -> Vec<PdPort> {
    (0..ec::PD_PORTS)
        .filter_map(|i| {
            let state = states.get(i as usize).copied().flatten();
            let power = powers.get(i as usize).copied().flatten();
            build_port(model, i, state, power)
        })
        .collect()
}

fn build_port(model: Model, index: u8, state: Option<RawPdState>, power: Option<RawPdPower>) -> Option<PdPort> {
    let location = slots::pd_port_location(model, index);
    let max_power_w = power
        .filter(|p| p.role == PowerRole::Sink && p.max_power_mw > 0)
        .map(|p| p.max_power_mw as f32 / 1000.0);

    if let Some(s) = state {
        let partner = s.partner();
        let connected = partner != Partner::Nothing;
        let power_role = match (connected, s.power_role) {
            (false, _) => PowerRole::None,
            (true, 0) => PowerRole::Sink,
            (true, 1) => PowerRole::Source,
            _ => PowerRole::None,
        };
        let data_role = match (connected, s.data_role) {
            (true, 0) => Some(DataRole::Device),
            (true, 1) => Some(DataRole::Host),
            _ => None,
        };
        let (v, a) = if connected {
            (s.voltage_mv as f32 / 1000.0, s.current_ma as f32 / 1000.0)
        } else {
            (0.0, 0.0)
        };
        return Some(PdPort {
            index,
            location,
            partner,
            power_role,
            data_role,
            pd_contract: s.pd_contract,
            voltage_v: v,
            current_a: a,
            power_w: v * a,
            max_power_w,
            vconn: connected && s.vconn,
            epr_active: s.epr_active,
            epr_supported: s.epr_supported,
            dp_alt_mode: connected && s.alt_mode & 0x03 != 0,
            alt_mode_raw: s.alt_mode,
            active_charger: power_role == PowerRole::Sink && s.active_port,
        });
    }

    // Older ECs without the Framework PD state command: use the generic power info
    let p = power?;
    let v = p.voltage_now_mv.max(p.voltage_max_mv) as f32 / 1000.0;
    let a = if p.role == PowerRole::Sink { p.current_max_ma as f32 / 1000.0 } else { 0.0 };
    Some(PdPort {
        index,
        location,
        partner: match p.role {
            PowerRole::None => Partner::Nothing,
            PowerRole::Source => Partner::Sink,
            PowerRole::Sink => Partner::Source,
        },
        power_role: p.role,
        data_role: None,
        pd_contract: max_power_w.is_some(),
        voltage_v: v,
        current_a: a,
        power_w: v * a,
        max_power_w,
        vconn: false,
        epr_active: false,
        epr_supported: false,
        dp_alt_mode: false,
        alt_mode_raw: 0,
        active_charger: p.role == PowerRole::Sink,
    })
}

pub fn build_charger(ac_present: bool, ports: &[PdPort]) -> Charger {
    let port = ports
        .iter()
        .find(|p| p.active_charger)
        .or_else(|| ports.iter().find(|p| p.power_role == PowerRole::Sink));
    Charger {
        ac_present,
        port: port.map(|p| p.index),
        voltage_v: port.map(|p| p.voltage_v),
        current_a: port.map(|p| p.current_a),
        contract_w: port.map(|p| p.power_w),
        epr: port.is_some_and(|p| p.epr_active),
    }
}

pub fn build_thermal(raw: RawThermal) -> Thermal {
    Thermal {
        sensors: raw
            .sensors
            .into_iter()
            .map(|(name, temp)| {
                let (celsius, error) = match temp {
                    RawTemp::Celsius(c) => (Some(c as f32), None),
                    RawTemp::Error(e) => (None, Some(e)),
                };
                TempSensor {
                    label: sensor_label(&name),
                    name,
                    celsius,
                    error,
                }
            })
            .collect(),
        fans: raw
            .fans
            .into_iter()
            .map(|(name, rpm, stalled)| Fan {
                name: fan_label(&name),
                rpm,
                stalled,
            })
            .collect(),
        throttle: raw.throttle.map(|(soft, hard)| Throttle { soft, hard }),
        source: DataSource::Ec,
    }
}

/// Friendly names for the EC's sensor names (e.g. "cpu_f75303@4d")
pub fn sensor_label(name: &str) -> String {
    let n = name.to_ascii_lowercase();
    let label = if n.starts_with("cpu@") || n.contains("peci") || n == "cpu" {
        "CPU"
    } else if n.starts_with("cpu_") {
        tr("CPU-Umgebung", "Near CPU")
    } else if n.contains("ddr") || n.contains("mem") {
        tr("Arbeitsspeicher", "Memory")
    } else if n.contains("local") {
        "Mainboard"
    } else if n.contains("batt") {
        tr("Akku", "Battery")
    } else if n.contains("gpu") {
        "GPU"
    } else if n.contains("apu") {
        "APU"
    } else if n.contains("charger") {
        tr("Ladeschaltung", "Charger circuit")
    } else {
        return name.to_owned();
    };
    label.to_owned()
}

fn fan_label(name: &str) -> String {
    if fw_ams_i18n::lang() == fw_ams_i18n::Lang::En {
        return name.to_owned();
    }
    match name {
        "APU Fan" => "APU-Lüfter".into(),
        "Left Fan" => "Lüfter links".into(),
        "Right Fan" => "Lüfter rechts".into(),
        "Front Fan" => "Lüfter vorne".into(),
        other => other.replace("Fan", "Lüfter"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock;

    fn battery(soc: f32) -> Option<Battery> {
        let mut b = mock::snapshot().battery.unwrap();
        b.soc_percent = soc;
        Some(b)
    }

    #[test]
    fn time_to_full_counts_to_100_percent_while_charging_full_once() {
        let mut power = crate::mock::raw_power();
        let b = power.battery.as_mut().unwrap();
        (b.charging, b.discharging, b.rate_ma) = (true, false, 1000);
        (b.full_mah, b.remaining_mah) = (3000, 2400);
        let limited = build_battery(&power, Some((0, 80)), false).unwrap();
        let full_once = build_battery(&power, Some((0, 80)), true).unwrap();
        assert_eq!(limited.minutes_remaining, Some(0), "already at the limit");
        assert_eq!(full_once.minutes_remaining, Some(36));
        assert!(full_once.full_once);
        assert_eq!(full_once.charge_limit_percent, Some(80), "the limit itself stays");
    }

    #[test]
    fn battery_filter_drops_a_single_zero_reading() {
        let mut f = BatteryFilter::default();
        let t = Instant::now();
        assert_eq!(f.filter_at(battery(60.0), t).unwrap().soc_percent, 60.0);
        // One poll reads 0 % (and 0 mAh full): keep 60 %
        let mut zero = battery(0.0);
        zero.as_mut().unwrap().full_mah = Some(0);
        assert_eq!(f.filter_at(zero, t + Duration::from_secs(1)).unwrap().soc_percent, 60.0);
        assert_eq!(f.filter_at(battery(0.0), t + Duration::from_secs(2)).unwrap().soc_percent, 60.0);
        // Normal readings continue
        assert_eq!(f.filter_at(battery(59.0), t + Duration::from_secs(3)).unwrap().soc_percent, 59.0);
        // Battery missing for one poll
        assert_eq!(f.filter_at(None, t + Duration::from_secs(4)).unwrap().soc_percent, 59.0);
    }

    #[test]
    fn battery_filter_accepts_a_lasting_change() {
        let mut f = BatteryFilter::default();
        let t = Instant::now();
        f.filter_at(battery(60.0), t);
        for i in 1..=GLITCHES_MAX {
            let s = Duration::from_secs(i as u64);
            assert_eq!(f.filter_at(battery(20.0), t + s).unwrap().soc_percent, 60.0);
        }
        let s = Duration::from_secs(10);
        assert_eq!(f.filter_at(battery(20.0), t + s).unwrap().soc_percent, 20.0);
    }

    #[test]
    fn battery_filter_trusts_readings_after_a_gap() {
        let mut f = BatteryFilter::default();
        let t = Instant::now();
        f.filter_at(battery(60.0), t);
        // Woken up after hours of standby
        let later = t + GLITCH_WINDOW + Duration::from_secs(3600);
        assert_eq!(f.filter_at(battery(20.0), later).unwrap().soc_percent, 20.0);
    }
}
