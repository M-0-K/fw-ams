import type { HistorySample } from "../bindings/HistorySample";
import type { Snapshot } from "../bindings/Snapshot";
import { num } from "../format";
import { tr } from "../i18n";

type Part = { label: string; value: number | null; color?: string; note?: string; strong?: boolean };

/**
 * Where the power goes, for the battery card. Only measured values: the EC knows the PD
 * contract (a maximum, not the actual input) and the battery power; the APU comes from the
 * SMU (advanced features + helper service). Display, RAM, SSD and Wi-Fi have no own sensor,
 * so on battery they are the rest and on AC they cannot be split off at all.
 */
export default function PowerFlow({ s, sample }: { s: Snapshot; sample: HistorySample | null }) {
  const b = s.battery;
  if (!b || b.powerW === null) return null;
  const apu = sample?.apuW ?? null;
  const ac = s.charger.acPresent;
  const charging = ac && b.powerW > 0 ? b.powerW : null;

  const parts: Part[] = [];
  let total: number | null;
  let scale: number;
  if (ac) {
    // Real input = laptop + charging, but only the contract maximum is known
    total = charging !== null || apu !== null ? (charging ?? 0) + (apu ?? 0) : null;
    scale = Math.max(s.charger.contractW ?? 0, total ?? 0);
    parts.push({ label: tr("APU (CPU + Grafik)", "APU (CPU + graphics)"), value: apu, color: "var(--series-1)" });
    parts.push({ label: tr("In den Akku", "Into the battery"), value: charging ?? 0, color: "var(--series-3)" });
    parts.push({
      label: tr("Display, RAM, SSD, WLAN", "Display, RAM, SSD, Wi-Fi"),
      value: null,
      note: tr("am Netzteil nicht messbar", "not measurable on AC"),
    });
  } else {
    total = -b.powerW;
    scale = total;
    parts.push({ label: tr("APU (CPU + Grafik)", "APU (CPU + graphics)"), value: apu, color: "var(--series-1)" });
    parts.push({
      label: tr("Display, RAM, SSD, WLAN", "Display, RAM, SSD, Wi-Fi"),
      value: apu !== null ? Math.max(total - apu, 0) : null,
      color: "var(--series-2)",
      note: apu !== null ? tr("Rest: gesamt minus APU", "rest: total minus APU") : undefined,
    });
  }
  const apuMissing = apu === null;
  const bar = parts.filter((p) => p.color && p.value !== null && p.value > 0);

  return (
    <div className="mt-6 border-t border-slate-100 pt-4 dark:border-slate-800">
      <div className="mb-3 flex flex-wrap items-baseline justify-between gap-2">
        <div className="label">{tr("Leistung aufgeschlüsselt", "Power breakdown")}</div>
        {ac && s.charger.contractW !== null && (
          <div className="text-xs text-slate-500">
            {tr("Netzteil liefert bis", "Charger supplies up to")} {num(s.charger.contractW, 0, "W")}
          </div>
        )}
      </div>
      <div
        className="flex h-3 w-full gap-0.5 overflow-hidden rounded-full bg-slate-100 dark:bg-slate-800"
        role="img"
        aria-label={tr("Leistungsaufteilung", "Power breakdown")}
      >
        {bar.map((p) => (
          <div
            key={p.label}
            className="h-full"
            style={{ width: `${scale > 0 ? ((p.value ?? 0) / scale) * 100 : 0}%`, background: p.color, transition: "width 0.6s" }}
            title={`${p.label}: ${num(p.value, 1, "W")}`}
          />
        ))}
      </div>
      <ul className="mt-3 grid grid-cols-1 gap-x-8 gap-y-1.5 text-sm sm:grid-cols-2">
        {ac && (
          <li className="flex items-center justify-between gap-3">
            <span className="flex items-center gap-2">
              <span className="inline-block h-3 w-3 rounded-sm bg-slate-400" />
              {tr("Eingang (Netzteil)", "Input (charger)")}
            </span>
            <span className="text-xs text-slate-500">
              {tr("vom EC nicht gemessen", "not measured by the EC")}
            </span>
          </li>
        )}
        {parts.map((p) => (
          <li key={p.label} className="flex items-center justify-between gap-3">
            <span className="flex min-w-0 items-center gap-2">
              <span
                className="inline-block h-3 w-3 shrink-0 rounded-sm border border-slate-300 dark:border-slate-600"
                style={p.color ? { background: p.color, borderColor: "transparent" } : undefined}
              />
              <span className="truncate">{p.label}</span>
            </span>
            {p.value !== null ? (
              <span className="shrink-0 font-semibold tabular-nums">{num(p.value, 1, "W")}</span>
            ) : (
              <span className="shrink-0 text-xs text-slate-500">
                {p.note ?? (apuMissing ? tr("nur mit Zusatzfunktionen + Hilfsdienst", "needs advanced features + helper service") : "—")}
              </span>
            )}
          </li>
        ))}
        <li className="flex items-center justify-between gap-3 border-t border-slate-100 pt-1.5 sm:col-span-2 dark:border-slate-800">
          <span className="font-medium">
            {ac ? tr("Gesamt (mindestens, ohne Display & Co.)", "Total (at least, without display etc.)") : tr("Gesamt (Akku-Entladung)", "Total (battery discharge)")}
          </span>
          <span className="text-lg font-semibold tabular-nums">{total !== null ? `${ac ? "≥ " : ""}${num(total, 1, "W")}` : "—"}</span>
        </li>
      </ul>
    </div>
  );
}
