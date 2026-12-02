import type { HistorySample } from "../bindings/HistorySample";
import { num } from "../format";
import { tr } from "../i18n";

type Segment = { label: string; value: number; color: string; note: string };

/**
 * Where the power goes right now: one stacked bar, segments with 2px gaps, every segment
 * labeled in the legend (never color alone). Only shows what is actually measured.
 */
export default function PowerBreakdown({ sample }: { sample: HistorySample | null }) {
  if (!sample) return <div className="text-sm text-slate-400">{tr("Sammle Daten…", "Collecting data…")}</div>;
  const { systemW, apuW, coresW, chargeW } = sample;

  const segments: Segment[] = [];
  if (apuW !== null) {
    if (coresW !== null && coresW <= apuW) {
      segments.push({
        label: tr("CPU-Kerne", "CPU cores"),
        value: coresW,
        color: "var(--series-1)",
        note: tr("Summe der Kernleistungen (SMU)", "Sum of the core powers (SMU)"),
      });
      segments.push({
        label: tr("Grafik, SoC, Speichercontroller", "Graphics, SoC, memory controller"),
        value: apuW - coresW,
        color: "var(--series-2)",
        note: tr("APU-Leistung minus Kerne", "APU power minus cores"),
      });
    } else {
      segments.push({
        label: tr("APU (CPU + Grafik + SoC)", "APU (CPU + graphics + SoC)"),
        value: apuW,
        color: "var(--series-1)",
        note: tr("PPT-Fast-Ist-Wert der SMU", "PPT fast actual value of the SMU"),
      });
    }
  }
  if (systemW !== null) {
    const rest = systemW - (apuW ?? 0);
    if (rest > 0) {
      segments.push({
        label:
          apuW !== null
            ? tr("Rest: Display, RAM, SSD, WLAN, Wandler", "Rest: display, RAM, SSD, Wi-Fi, converters")
            : tr("Gesamtsystem", "Whole system"),
        value: rest,
        color: "var(--series-3)",
        note:
          apuW !== null
            ? tr("Akku-Entladeleistung minus APU", "Battery discharge power minus APU")
            : tr("Akku-Entladeleistung", "Battery discharge power"),
      });
    }
  }
  const total = systemW ?? segments.reduce((a, s) => a + s.value, 0);

  return (
    <div>
      <div className="mb-3 flex items-baseline gap-3">
        <span className="text-3xl font-semibold tabular-nums">{num(total, 1, "W")}</span>
        <span className="text-sm text-slate-500">
          {systemW !== null
            ? tr("Gesamtsystem (Akku-Entladung)", "Whole system (battery discharge)")
            : tr("APU – Gesamtsystem nur im Akkubetrieb messbar", "APU – whole system only measurable on battery")}
        </span>
      </div>
      <div
        className="flex h-6 w-full gap-0.5 overflow-hidden rounded-md bg-slate-100 dark:bg-slate-800"
        role="img"
        aria-label={tr("Leistungsaufteilung", "Power breakdown")}
      >
        {segments.map((s) => (
          <div
            key={s.label}
            className="h-full first:rounded-l-md last:rounded-r-md"
            style={{ width: `${total > 0 ? (s.value / total) * 100 : 0}%`, background: s.color, transition: "width 0.6s" }}
            title={`${s.label}: ${num(s.value, 1, "W")}`}
          />
        ))}
      </div>
      <ul className="mt-3 space-y-1.5 text-sm">
        {segments.map((s) => (
          <li key={s.label} className="flex items-center justify-between gap-3">
            <span className="flex min-w-0 items-center gap-2">
              <span className="inline-block h-3 w-3 shrink-0 rounded-sm" style={{ background: s.color }} />
              <span className="truncate">{s.label}</span>
              <span className="hidden text-xs text-slate-400 sm:inline">{s.note}</span>
            </span>
            <span className="shrink-0 tabular-nums">
              <span className="font-semibold">{num(s.value, 1, "W")}</span>
              {total > 0 && <span className="ml-2 text-xs text-slate-500">{num((s.value / total) * 100, 0, "%")}</span>}
            </span>
          </li>
        ))}
        {chargeW !== null && (
          <li className="flex justify-between text-slate-500">
            <span>{tr("Ladeleistung in den Akku (zusätzlich vom Netzteil)", "Charge power into the battery (extra from the charger)")}</span>
            <span className="tabular-nums">{num(chargeW, 1, "W")}</span>
          </li>
        )}
        {segments.length === 0 && <li className="text-slate-400">{tr("Keine Leistungsdaten verfügbar.", "No power data available.")}</li>}
      </ul>
    </div>
  );
}
