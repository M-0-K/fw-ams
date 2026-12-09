import type { Snapshot } from "../bindings/Snapshot";
import BatteryRing from "../components/BatteryRing";
import LaptopDiagram from "../components/LaptopDiagram";
import PowerFlow from "../components/PowerFlow";
import Stat from "../components/Stat";
import { chargeStateLabel, duration, na, num, signed, tempColor } from "../format";
import { tr } from "../i18n";
import { useTuner } from "../api";

export default function Overview({ s, onOpenPorts }: { s: Snapshot; onOpenPorts: (slot?: number) => void }) {
  const b = s.battery;
  // Empty unless advanced features run the tuner sampler (APU power)
  const { history } = useTuner();
  const last = history.length ? history[history.length - 1] : null;
  const chargerPort = s.ports.find((p) => p.index === s.charger.port);
  const hottest = s.thermal?.sensors
    .filter((x) => x.celsius !== null)
    .sort((a, c) => (c.celsius ?? 0) - (a.celsius ?? 0))[0];
  const fan = s.thermal?.fans[0];

  return (
    <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
      <section className="card md:col-span-2">
        <h2 className="mb-4 font-semibold">{tr("Akku", "Battery")}</h2>
        {b ? (
          <div className="flex flex-wrap items-center gap-8">
            <BatteryRing percent={b.socPercent} state={b.state} limit={b.fullOnce ? 100 : b.chargeLimitPercent} />
            <div className="grid flex-1 grid-cols-2 gap-x-8 gap-y-4 md:grid-cols-3">
              <Stat
                label={tr("Status", "State")}
                value={chargeStateLabel[b.state]}
                sub={b.critical ? tr("kritisch", "critical") : undefined}
              />
              <Stat
                label={tr("Leistung", "Power")}
                value={signed(b.powerW, 1, "W")}
                sub={`${num(b.voltageV, 2, "V")} · ${signed(b.currentA, 2, "A")}`}
              />
              <Stat
                label={
                  b.state !== "charging"
                    ? tr("Restlaufzeit", "Time left")
                    : b.fullOnce
                      ? tr("Bis voll", "Until full")
                      : tr("Bis Ladelimit", "Until charge limit")
                }
                value={duration(b.minutesRemaining)}
              />
              <Stat
                label={tr("Gesundheit", "Health")}
                value={num(b.healthPercent, 1, "%")}
                sub={`${b.fullMah ?? "?"} / ${b.designMah ?? "?"} mAh`}
              />
              <Stat label={tr("Ladezyklen", "Charge cycles")} value={b.cycleCount ?? na()} />
              <Stat
                label={tr("Ladelimit", "Charge limit")}
                value={b.fullOnce ? "100 %" : b.chargeLimitPercent !== null ? `${b.chargeLimitPercent} %` : na()}
                sub={
                  b.fullOnce
                    ? tr(`einmalig, danach ${b.chargeLimitPercent ?? "?"} %`, `once, then ${b.chargeLimitPercent ?? "?"} %`)
                    : undefined
                }
              />
              <Stat label={tr("Temperatur", "Temperature")} value={num(b.temperatureC, 1, "°C")} />
              <Stat label={tr("Akku", "Battery")} value={b.model ?? na()} sub={b.manufacturer ?? undefined} />
            </div>
          </div>
        ) : (
          <div className="text-slate-400">{tr("Kein Akku gefunden", "No battery found")}</div>
        )}
        {b && <PowerFlow s={s} sample={last} />}
      </section>

      <section className="card">
        <h2 className="mb-4 font-semibold">{tr("Ladegerät", "Charger")}</h2>
        <div className="grid grid-cols-2 gap-4">
          <Stat label={tr("Netzteil", "AC adapter")} value={s.charger.acPresent ? tr("angeschlossen", "connected") : "—"} />
          <Stat label="Port" value={chargerPort?.location.label ?? "—"} />
          <Stat
            label={tr("Vertrag", "Contract")}
            value={num(s.charger.contractW, 0, "W")}
            sub={
              s.charger.voltageV !== null
                ? `${num(s.charger.voltageV, 1, "V")} × ${num(s.charger.currentA, 2, "A")}`
                : undefined
            }
          />
          <Stat label="EPR" value={s.charger.epr ? tr("aktiv", "active") : tr("nein", "no")} />
        </div>
      </section>

      <section className="card">
        <h2 className="mb-4 font-semibold">{tr("Thermik", "Thermals")}</h2>
        <div className="grid grid-cols-2 gap-4">
          <Stat
            label={hottest ? `Max. (${hottest.label})` : tr("Temperatur", "Temperature")}
            value={
              <span className="flex items-center gap-2">
                <span className={`h-2.5 w-2.5 rounded-full ${tempColor(hottest?.celsius ?? null)}`} />
                {num(hottest?.celsius ?? null, 0, "°C")}
              </span>
            }
          />
          <Stat
            label={fan?.name ?? tr("Lüfter", "Fan")}
            value={fan?.rpm !== undefined && fan?.rpm !== null ? `${fan.rpm} RPM` : na()}
          />
          <Stat
            label={tr("Drosselung", "Throttling")}
            value={
              s.thermal?.throttle
                ? s.thermal.throttle.hard
                  ? tr("hart", "hard")
                  : s.thermal.throttle.soft
                    ? tr("aktiv", "active")
                    : tr("nein", "no")
                : na()
            }
          />
        </div>
      </section>

      <section className="card md:col-span-2">
        <div className="mb-4 flex items-center justify-between">
          <h2 className="font-semibold">Expansion Cards</h2>
          <button onClick={() => onOpenPorts()} className="text-sm text-accent hover:underline">
            Details →
          </button>
        </div>
        <LaptopDiagram slots={s.slots} compact onSelect={onOpenPorts} />
      </section>
    </div>
  );
}
