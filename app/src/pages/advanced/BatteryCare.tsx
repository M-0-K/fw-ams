import { chargeFullOnce, chargeFullOnceCancel, setSettings } from "../../api";
import type { ChargeControl } from "../../bindings/ChargeControl";
import type { ChargeParam } from "../../bindings/ChargeParam";
import type { Settings } from "../../bindings/Settings";
import type { Snapshot } from "../../bindings/Snapshot";
import { NumberInput, Row, Switch } from "../../components/controls";
import { StatusBadge } from "../../components/TuneTable";
import { Button, Card, Notice } from "../../components/ui";
import { num, time } from "../../format";
import { tr } from "../../i18n";
import type { Run } from "./shared";

const rates = () => [
  { value: 0, label: tr("Kein Limit", "No limit") },
  { value: 0.7, label: `${num(0.7, 1)} C` },
  { value: 0.5, label: tr(`${num(0.5, 1)} C (schonend)`, `${num(0.5, 1)} C (gentle)`) },
  { value: 0.3, label: tr(`${num(0.3, 1)} C (sehr schonend)`, `${num(0.3, 1)} C (very gentle)`) },
];

function ChargeRow({ title, p, unit }: { title: string; p: ChargeParam | undefined; unit: string }) {
  if (!p) return null;
  return (
    <tr>
      <td className="py-2 pr-3 font-medium">{title}</td>
      <td className="px-3 py-2 text-right tabular-nums">{p.desired === null ? tr("Standard", "Default") : num(p.desired, 0, unit)}</td>
      <td className="px-3 py-2 text-right tabular-nums">{num(p.sent, 0, unit)}</td>
      <td className="px-3 py-2 text-right font-semibold tabular-nums">{num(p.actual, 0, unit)}</td>
      <td className="py-2 pl-3">
        <StatusBadge status={p.status} />
        {p.error && <div className="mt-1 text-xs text-slate-500">{p.error}</div>}
      </td>
    </tr>
  );
}

export default function BatteryCare({
  charge,
  settings,
  s,
  run,
}: {
  charge: ChargeControl | null;
  settings: Settings;
  s: Snapshot;
  run: Run;
}) {
  const b = settings.battery;
  const save = (patch: Partial<Settings["battery"]>) =>
    run(() => setSettings({ ...settings, battery: { ...b, ...patch } }), tr("Gespeichert ✓", "Saved ✓"));
  const design = charge?.designMah ?? s.battery?.designMah ?? null;
  const voltage = s.battery?.voltageV ?? 15.5;

  return (
    <div className="grid grid-cols-1 gap-4 xl:grid-cols-2">
      <Card title={tr("Ladelimit", "Charge limit")}>
        <div className="divide-y divide-slate-100 dark:divide-slate-800">
          <Row
            title={tr("Ladelimit von fw-ams verwalten", "Let fw-ams manage the charge limit")}
            desc={tr(
              "Schreibt das Limit in den Embedded Controller (wie die BIOS-Einstellung) und setzt es nach Neustart/Netzteilwechsel erneut. Ausschalten stellt den vorherigen Wert wieder her.",
              "Writes the limit into the embedded controller (like the BIOS setting) and sets it again after a restart or charger change. Switching off restores the previous value.",
            )}
          >
            <Switch
              label={tr("Ladelimit verwalten", "Manage charge limit")}
              checked={b.manageChargeLimit}
              onChange={(v) => save({ manageChargeLimit: v })}
            />
          </Row>
          <Row
            title={tr("Laden bis", "Charge up to")}
            desc={tr("Für Dauerbetrieb am Netzteil sind 60–80 % akkuschonend.", "For constant use on AC, 60–80 % is gentle on the battery.")}
          >
            <NumberInput
              value={b.chargeMax}
              min={25}
              max={100}
              unit="%"
              disabled={!b.manageChargeLimit}
              onCommit={(v) => save({ chargeMax: v })}
            />
          </Row>
          <Row
            title={tr("Wieder laden unter", "Recharge below")}
            desc={tr(
              "Untere Grenze des Haltebereichs. Die aktuelle Framework-Firmware ignoriert diesen Wert laut Community noch.",
              "Lower end of the hold range. According to the community, current Framework firmware still ignores this value.",
            )}
          >
            <NumberInput
              value={b.chargeMin}
              min={0}
              max={Math.max(0, b.chargeMax - 5)}
              unit="%"
              disabled={!b.manageChargeLimit}
              onCommit={(v) => save({ chargeMin: v })}
            />
          </Row>
          <Row
            title={tr("Einmalig auf 100 % laden", "Charge to 100 % once")}
            desc={tr(
              "Z. B. vor einer Reise. Sobald der Akku voll ist (spätestens nach 12 h) oder du abbrichst, gilt das Limit wieder; Ab- und Anstecken unterbricht das nicht.",
              "E.g. before a trip. Once the battery is full (after 12 h at the latest) or you cancel, the limit applies again; unplugging and plugging in does not interrupt it.",
            )}
          >
            {charge?.fullOnceActive ? (
              <Button onClick={() => run(chargeFullOnceCancel, tr("Ladelimit gilt wieder", "Charge limit applies again"))}>
                {tr("Abbrechen", "Cancel")}
              </Button>
            ) : (
              <Button
                disabled={!charge?.available}
                onClick={() => run(chargeFullOnce, tr("Lädt diesmal bis 100 %", "Charging to 100 % this time"))}
              >
                {tr("Voll laden", "Charge full")}
              </Button>
            )}
          </Row>
        </div>
      </Card>

      <Card title={tr("Ladestrom", "Charge current")}>
        <p className="mb-3 text-sm text-slate-500">
          {tr(
            "Ein niedriger Ladestrom schont den Akku und hält ihn kühler, das Laden dauert dafür länger. Die EC vergisst den Wert beim Herunterfahren; fw-ams setzt ihn beim Start und beim Einstecken erneut.",
            "A low charge current is gentle on the battery and keeps it cooler, but charging takes longer. The EC forgets the value on shutdown; fw-ams sets it again at start and when the charger is plugged in.",
          )}
        </p>
        <div className="grid grid-cols-2 gap-2" role="radiogroup" aria-label={tr("Ladestrom", "Charge current")}>
          {rates().map((r) => {
            const ma = design !== null && r.value > 0 ? r.value * design : null;
            return (
              <button
                key={r.value}
                role="radio"
                aria-checked={b.chargeRate === r.value}
                onClick={() => save({ chargeRate: r.value })}
                className={`rounded-lg border px-3 py-2 text-left text-sm transition ${
                  b.chargeRate === r.value ? "border-accent bg-accent/10" : "border-slate-300 hover:border-accent dark:border-slate-600"
                }`}
              >
                <div className="font-medium">{r.label}</div>
                <div className="text-xs text-slate-500">
                  {ma !== null ? `${num(ma, 0, "mA")} ≈ ${num((ma / 1000) * voltage, 0, "W")}` : tr("EC-Standard", "EC default")}
                </div>
              </button>
            );
          })}
        </div>
      </Card>

      <Card title={tr("Status (Embedded Controller)", "Status (embedded controller)")}>
        {!charge?.available && (
          <Notice tone="warn" className="mb-2">
            {tr("Kein EC-Zugriff – Werte werden gesendet, sobald er da ist.", "No EC access – values are sent as soon as it is there.")}
          </Notice>
        )}
        <table className="w-full text-sm">
          <thead>
            <tr className="border-b border-slate-200 text-left text-xs uppercase tracking-wide text-slate-500 dark:border-slate-800">
              <th className="py-2 pr-3 font-medium">{tr("Wert", "Value")}</th>
              <th className="px-3 py-2 text-right font-medium">{tr("Eingestellt", "Set")}</th>
              <th className="px-3 py-2 text-right font-medium">{tr("Gesendet", "Sent")}</th>
              <th className="px-3 py-2 text-right font-medium">{tr("Ist (EC)", "Actual (EC)")}</th>
              <th className="py-2 pl-3 font-medium">Status</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100 dark:divide-slate-800">
            <ChargeRow title={tr("Laden bis", "Charge up to")} p={charge?.max} unit="%" />
            <ChargeRow title={tr("Wieder laden unter", "Recharge below")} p={charge?.min} unit="%" />
            <ChargeRow title={tr("Ladestrom", "Charge current")} p={charge?.current} unit="mA" />
          </tbody>
        </table>
        <div className="mt-2 space-y-0.5 text-xs text-slate-500">
          {charge?.originalMax != null && (
            <p>
              {tr(
                `Vor fw-ams: Laden bis ${charge.originalMax} % – wird beim Ausschalten der Verwaltung wiederhergestellt.`,
                `Before fw-ams: charge up to ${charge.originalMax} % – restored when management is switched off.`,
              )}
            </p>
          )}
          {charge?.fullOnceMs != null &&
            (charge.fullOnceActive ? (
              <p>
                {tr(
                  `Lädt seit ${time(charge.fullOnceMs)} einmalig bis 100 % – danach gilt das Ladelimit wieder.`,
                  `Charging to 100 % once since ${time(charge.fullOnceMs)} – the charge limit applies again afterwards.`,
                )}
              </p>
            ) : (
              <p>
                {tr(
                  `„Voll laden“ zuletzt ausgelöst um ${time(charge.fullOnceMs)}.`,
                  `"Charge full" last triggered at ${time(charge.fullOnceMs)}.`,
                )}
              </p>
            ))}
        </div>
      </Card>

      <Card title={tr("Niedriger Akkustand", "Low battery")}>
        <p className="text-sm text-slate-500">
          {tr(
            `Warnung bei ${settings.alerts.batteryLowPercent} %, kritisch bei ${settings.alerts.batteryCriticalPercent} %. Automatischer Sparmodus: ${b.saver ? `ab ${b.saverPercent} %` : "aus"}. Einstellbar unter Einstellungen.`,
            `Warning at ${settings.alerts.batteryLowPercent} %, critical at ${settings.alerts.batteryCriticalPercent} %. Automatic power saver: ${b.saver ? `from ${b.saverPercent} %` : "off"}. Adjustable under Settings.`,
          )}
        </p>
      </Card>
    </div>
  );
}
