import type { Snapshot } from "../bindings/Snapshot";
import { na, num, tempColor } from "../format";
import { tr } from "../i18n";

const MAX_TEMP = 110;

export default function ThermalPage({ s }: { s: Snapshot }) {
  const t = s.thermal;
  if (!t) return <div className="card text-slate-400">{tr("Keine Thermik-Daten verfügbar.", "No thermal data available.")}</div>;

  return (
    <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
      <section className="card lg:col-span-2">
        <h2 className="mb-4 font-semibold">{tr("Temperaturen", "Temperatures")}</h2>
        <div className="space-y-3">
          {t.sensors.map((sensor) => (
            <div key={sensor.name} className="grid grid-cols-[10rem_1fr_4rem] items-center gap-3">
              <div>
                <div className="text-sm font-medium">{sensor.label}</div>
                <div className="text-xs text-slate-500">{sensor.name}</div>
              </div>
              <div className="h-3 overflow-hidden rounded-full bg-slate-200 dark:bg-slate-800">
                <div
                  className={`h-full rounded-full ${tempColor(sensor.celsius)}`}
                  style={{ width: `${Math.min(100, ((sensor.celsius ?? 0) / MAX_TEMP) * 100)}%`, transition: "width 0.6s" }}
                />
              </div>
              <div className="text-right font-semibold tabular-nums">
                {sensor.error ?? num(sensor.celsius, 0, "°C")}
              </div>
            </div>
          ))}
        </div>
      </section>

      <section className="card">
        <h2 className="mb-4 font-semibold">{tr("Lüfter", "Fans")}</h2>
        {t.fans.length === 0 && <div className="text-slate-400">{tr("Keine Lüfter gemeldet", "No fans reported")}</div>}
        {t.fans.map((f) => (
          <div key={f.name} className="flex items-center justify-between py-1">
            <span>{f.name}</span>
            <span className="value">
              {f.stalled ? (
                <span className="text-red-500">{tr("blockiert", "stalled")}</span>
              ) : f.rpm !== null ? (
                `${f.rpm} RPM`
              ) : (
                na()
              )}
            </span>
          </div>
        ))}
      </section>

      <section className="card">
        <h2 className="mb-4 font-semibold">{tr("Drosselung", "Throttling")}</h2>
        {t.throttle ? (
          <div className="grid grid-cols-2 gap-3">
            {(
              [
                [tr("Soft (Leistungslimit)", "Soft (power limit)"), t.throttle.soft],
                [tr("Hart (PROCHOT#)", "Hard (PROCHOT#)"), t.throttle.hard],
              ] as const
            ).map(([k, v]) => (
              <div
                key={k}
                className={`rounded-lg p-3 text-center ${v ? "bg-red-100 text-red-800 dark:bg-red-950 dark:text-red-200" : "bg-emerald-50 text-emerald-800 dark:bg-emerald-950 dark:text-emerald-200"}`}
              >
                <div className="text-xs">{k}</div>
                <div className="font-semibold">{v ? tr("aktiv", "active") : tr("inaktiv", "inactive")}</div>
              </div>
            ))}
          </div>
        ) : (
          <div className="text-slate-400">{tr("vom EC nicht gemeldet", "not reported by the EC")}</div>
        )}
      </section>
    </div>
  );
}
