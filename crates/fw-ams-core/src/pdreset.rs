//! "Renegotiate USB-PD" (issue #8): which ports a PD controller reset affects and when it is
//! not safe. The reset itself is `EcSource::pd_reset_controller`.

use crate::model::{Partner, Snapshot};
use crate::source::ec::pd_neighbour;
use fw_ams_i18n::tr;

/// Below this charge a reset of the controller that powers the laptop is refused: the
/// charger drops out for a moment and the battery has to carry the system
pub const MIN_SOC_WHILE_CHARGING: f32 = 20.0;

/// PD port indices a reset of `index`'s controller affects (the port and its neighbour), or
/// the reason it must not happen now.
pub fn check(s: &Snapshot, index: u8) -> Result<Vec<u8>, String> {
    let neighbour = pd_neighbour(index).ok_or_else(|| {
        tr!(
            "Für diesen Port wird Neu-Aushandeln nicht unterstützt.",
            "Renegotiating is not supported for this port."
        )
    })?;
    let port = s.ports.iter().find(|p| p.index == index);
    if port.is_none_or(|p| p.partner == Partner::Nothing) {
        return Err(tr!(
            "An diesem Port ist nichts angeschlossen.",
            "Nothing is connected to this port."
        ));
    }
    let affected = vec![index, neighbour];
    let powers_laptop = s
        .ports
        .iter()
        .any(|p| affected.contains(&p.index) && p.active_charger)
        || s.charger.port.is_some_and(|c| affected.contains(&c));
    let soc = s.battery.as_ref().map(|b| b.soc_percent);
    if powers_laptop && soc.is_none_or(|soc| soc < MIN_SOC_WHILE_CHARGING) {
        return Err(tr!(
            "Der Laptop wird über diesen PD-Controller versorgt und der Akku ist zu leer ({}). Erst aufladen oder ein Ladegerät an der anderen Seite anschließen.",
            "The laptop is powered through this PD controller and the battery is too low ({}). Charge first or plug a charger into the other side.",
            soc.map(|p| format!("{p:.0} %")).unwrap_or_else(|| tr!("kein Akku", "no battery"))
        ));
    }
    Ok(affected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock;

    #[test]
    fn affects_the_port_and_its_neighbour() {
        let s = mock::snapshot();
        // Mock: charger on PD port 3 (left back), battery well charged
        assert_eq!(check(&s, 3).unwrap(), vec![3, 2]);
    }

    #[test]
    fn refuses_empty_ports_and_unknown_controllers() {
        let mut s = mock::snapshot();
        s.ports.iter_mut().find(|p| p.index == 0).unwrap().partner = Partner::Nothing;
        assert!(check(&s, 0).is_err(), "nothing connected");
        assert!(check(&s, 7).is_err(), "no such controller");
    }

    #[test]
    fn refuses_when_the_battery_cannot_carry_the_laptop() {
        let mut s = mock::snapshot();
        s.battery.as_mut().unwrap().soc_percent = 10.0;
        let err = fw_ams_i18n::with_lang(fw_ams_i18n::Lang::En, || check(&s, 3).unwrap_err());
        assert!(err.contains("battery is too low (10 %)"), "{err}");
        s.battery = None;
        assert!(check(&s, 2).is_err(), "neighbour of the charging port, no battery");
    }
}
