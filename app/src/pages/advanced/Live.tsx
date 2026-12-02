import type { HistorySample } from "../../bindings/HistorySample";
import type { SmuTelemetry } from "../../bindings/SmuTelemetry";
import type { TunerView } from "../../bindings/TunerView";
import { CHART_WINDOWS_MIN } from "../../api";
import LineChart from "../../components/LineChart";
import PowerBreakdown from "../../components/PowerBreakdown";
import Stat from "../../components/Stat";
import { Card } from "../../components/ui";
import { na, num } from "../../format";
import { tr } from "../../i18n";

/** Which limit the APU is running into right now */
function limiters(t: SmuTelemetry | null | undefined): string[] {
  if (!t) return [];
  const hit = (v: number | null, l: number | null) => v !== null && l !== null && l > 0 && v >= l * 0.97;
  const out: string[] = [];
  if (hit(t.stapm.value, t.stapm.limit)) out.push(tr("Dauerleistung (STAPM)", "Sustained power (STAPM)"));
  if (hit(t.slow.value, t.slow.limit)) out.push("Boost (PPT Slow)");
  if (hit(t.fast.value, t.fast.limit)) out.push(tr("Kurzboost (PPT Fast)", "Short boost (PPT Fast)"));
  if (hit(t.tctl.value, t.tctl.limit)) out.push(tr("Temperaturgrenze (Tctl)", "Temperature limit (Tctl)"));
  return out;
}

/** Segmented control for the chart time span */
function WindowPicker({ value, onChange }: { value: number; onChange: (min: number) => void }) {
  return (
    <div className="flex items-center justify-end gap-2 text-xs">
      <span className="text-slate-500">{tr("Zeitraum", "Time span")}</span>
      <div
        className="inline-flex overflow-hidden rounded-lg border border-slate-300 dark:border-slate-600"
        role="radiogroup"
        aria-label={tr("Zeitraum", "Time span")}
      >
        {CHART_WINDOWS_MIN.map((m) => (
          <button
            key={m}
            type="button"
            role="radio"
            aria-checked={value === m}
            onClick={() => onChange(m)}
            className={`px-2.5 py-1 font-medium tabular-nums transition focus-visible:outline-2 focus-visible:outline-accent ${
              value === m
                ? "bg-accent text-white"
                : "text-slate-600 hover:bg-slate-100 dark:text-slate-300 dark:hover:bg-slate-800"
            }`}
          >
            {m} min
          </button>
        ))}
      </div>
    </div>
  );
}

export default function Live({
  view,
  history,
  windowMin,
  onWindow,
}: {
  view: TunerView;
  history: HistorySample[];
  /** Chart time span, minutes */
  windowMin: number;
  onWindow: (min: number) => void;
}) {
  const t = view.state.telemetry;
  const os = view.os;
  const last = history.length ? history[history.length - 1] : null;
  const limits = limiters(t);
  const windowMs = windowMin * 60_000;

  return (
    <div className="space-y-4">
      <div className="card grid grid-cols-2 gap-4 md:grid-cols-6">
        <Stat label={tr("APU jetzt", "APU now")} value={num(last?.apuW, 1, "W")} sub={tr("PPT Fast, Ist-Wert", "PPT Fast, actual value")} />
        <Stat label={tr("APU gemittelt", "APU averaged")} value={num(t?.stapm.value, 1, "W")} sub={`Limit ${num(t?.stapm.limit, 1, "W")}`} />
        <Stat
          label={tr("CPU-Temperatur", "CPU temperature")}
          value={num(t?.tctl.value, 0, "°C")}
          sub={`${tr("Grenze", "Limit")} ${num(t?.tctl.limit, 0, "°C")}`}
        />
        <Stat label={tr("CPU-Last", "CPU load")} value={num(os.usagePercent, 0, "%")} />
        <Stat
          label={tr("Takt Ø / max", "Clock avg / max")}
          value={`${num(last?.avgMhz, 0)} / ${num(last?.maxMhz, 0, "MHz")}`}
          sub={`${tr("Basis", "Base")} ${num(os.baseMhz, 0, "MHz")}`}
        />
        <Stat
          label={tr("Begrenzt durch", "Limited by")}
          value={<span className="text-base">{!t ? na() : limits.length ? limits.join(", ") : tr("nichts", "nothing")}</span>}
          sub={t ? tr("Ist-Wert ≥ 97 % des Limits", "actual value ≥ 97 % of the limit") : tr("braucht SMU-Zugriff", "needs SMU access")}
        />
      </div>

      <div className="grid grid-cols-1 gap-4 xl:grid-cols-[minmax(0,2fr)_minmax(0,1fr)]">
        <section className="card space-y-6">
          <WindowPicker value={windowMin} onChange={onWindow} />
          <LineChart
            title={tr("Leistungsaufnahme", "Power draw")}
            unit="W"
            windowMs={windowMs}
            samples={history}
            series={[
              { label: tr("APU jetzt", "APU now"), color: "var(--series-1)", get: (x) => x.apuW },
              { label: tr("APU gemittelt", "APU averaged"), color: "var(--series-2)", get: (x) => x.stapmW },
              { label: tr("Gesamtsystem", "Whole system"), color: "var(--series-3)", get: (x) => x.systemW },
            ]}
            refs={[
              { label: tr("STAPM-Limit", "STAPM limit"), get: (x) => x.stapmLimit },
              { label: tr("Fast-Limit", "Fast limit"), get: (x) => x.fastLimit },
            ]}
          />
          <LineChart
            title={tr("CPU-Temperatur (Tctl)", "CPU temperature (Tctl)")}
            unit="°C"
            digits={0}
            zero={false}
            windowMs={windowMs}
            samples={history}
            series={[{ label: "Tctl", color: "var(--series-1)", get: (x) => x.tctlC }]}
            refs={[{ label: tr("Grenze", "Limit"), get: (x) => x.tctlLimit }]}
          />
          <LineChart
            title={tr("CPU-Takt", "CPU clock")}
            unit="MHz"
            digits={0}
            zero={false}
            windowMs={windowMs}
            samples={history}
            series={[
              { label: tr("Höchster Kern", "Fastest core"), color: "var(--series-1)", get: (x) => x.maxMhz },
              { label: tr("Durchschnitt", "Average"), color: "var(--series-2)", get: (x) => x.avgMhz },
            ]}
          />
        </section>
        <div className="space-y-4">
          <Card title={tr("Wohin geht die Leistung?", "Where does the power go?")}>
            <PowerBreakdown sample={last} />
          </Card>
          <Cores view={view} />
        </div>
      </div>
    </div>
  );
}

function Cores({ view }: { view: TunerView }) {
  const cores = view.state.telemetry?.cores ?? [];
  const os = view.os;
  if (cores.length > 0) {
    return (
      <Card title={tr("Kerne (SMU)", "Cores (SMU)")}>
        <div className="grid grid-cols-2 gap-2">
          {cores.map((c, i) => (
            <div key={i} className="rounded-lg bg-slate-50 p-2 text-xs tabular-nums dark:bg-slate-800/60">
              <div className="mb-1 font-semibold">
                {tr("Kern", "Core")} {i}
              </div>
              <div>{num(c.mhz, 0, "MHz")}</div>
              <div className="text-slate-500">
                {num(c.volt, 3, "V")} · {num(c.powerW, 2, "W")} · {num(c.tempC, 0, "°C")}
              </div>
            </div>
          ))}
        </div>
      </Card>
    );
  }
  return (
    <Card title="Threads (Windows)">
      {os.threadMhz.length === 0 ? (
        <div className="text-sm text-slate-400">{tr("Keine Leistungsindikatoren verfügbar.", "No performance counters available.")}</div>
      ) : (
        <div className="space-y-1.5">
          {os.threadMhz.map((mhz, i) => (
            <div key={i} className="grid grid-cols-[3rem_1fr_4.5rem] items-center gap-2 text-xs tabular-nums">
              <span className="text-slate-500">#{i}</span>
              <div className="h-2 overflow-hidden rounded-full bg-slate-200 dark:bg-slate-800">
                <div
                  className="h-full rounded-full"
                  style={{ width: `${Math.min(100, os.threadUsage[i] ?? 0)}%`, background: "var(--series-1)", transition: "width 0.6s" }}
                />
              </div>
              <span className="text-right">{num(mhz, 0, "MHz")}</span>
            </div>
          ))}
          <p className="pt-2 text-xs text-slate-500">
            {tr(
              "Balken = Auslastung, Zahl = effektiver Takt (Windows-Leistungsindikatoren). Spannung und Leistung pro Kern sind für diese PM-Tabelle noch nicht zugeordnet.",
              "Bar = load, number = effective clock (Windows performance counters). Voltage and power per core are not mapped for this PM table yet.",
            )}
          </p>
        </div>
      )}
    </Card>
  );
}
