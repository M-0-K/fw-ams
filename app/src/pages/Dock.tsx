import { useEffect, useState, type ReactNode } from "react";
import { getDock, getDockText } from "../api";
import type { Dock } from "../bindings/Dock";
import type { DockDevice } from "../bindings/DockDevice";
import type { DockKind } from "../bindings/DockKind";
import type { DockMonitor } from "../bindings/DockMonitor";
import type { DockNetwork } from "../bindings/DockNetwork";
import type { DockReport } from "../bindings/DockReport";
import type { DriverInfo } from "../bindings/DriverInfo";
import type { MonitorOutput } from "../bindings/MonitorOutput";
import type { UsbSpeed } from "../bindings/UsbSpeed";
import { Button, Card, Notice, Toast, useFlash } from "../components/ui";
import { num } from "../format";
import { localized, tr } from "../i18n";

/** The page reads the OS each time (a few hundred ms): poll slowly and only while open */
const POLL_MS = 3000;

const kindStyle: Record<DockKind, { label: string; color: string }> = localized(() => ({
  thunderbolt: { label: "Thunderbolt", color: "bg-amber-500 text-white" },
  usb4: { label: "USB4", color: "bg-sky-600 text-white" },
  usbC: { label: tr("USB-C Alt Mode", "USB-C Alt Mode"), color: "bg-sky-500 text-white" },
  displayLink: { label: "DisplayLink", color: "bg-violet-500 text-white" },
  hub: { label: tr("USB-Hub", "USB hub"), color: "bg-slate-500 text-white" },
}));

const outputLabel: Record<MonitorOutput, string> = localized(() => ({
  internal: tr("intern", "internal"),
  displayPort: "DisplayPort",
  displayPortTunnel: tr("DP über Thunderbolt", "DP over Thunderbolt"),
  hdmi: "HDMI",
  dvi: "DVI",
  indirect: tr("über USB", "over USB"),
  wireless: tr("kabellos", "wireless"),
  other: tr("unbekannt", "unknown"),
}));

const speedStyle: Record<UsbSpeed, { label: string; color: string }> = localized(() => ({
  low: { label: "USB 1.0", color: "bg-slate-200 text-slate-700 dark:bg-slate-700 dark:text-slate-200" },
  full: { label: "USB 1.1", color: "bg-slate-200 text-slate-700 dark:bg-slate-700 dark:text-slate-200" },
  high: { label: "USB 2.0", color: "bg-sky-100 text-sky-800 dark:bg-sky-900/60 dark:text-sky-200" },
  super: { label: "USB 3 · 5G", color: "bg-emerald-100 text-emerald-800 dark:bg-emerald-900/60 dark:text-emerald-200" },
  superPlus: { label: "USB 3 · 10G+", color: "bg-emerald-200 text-emerald-900 dark:bg-emerald-800/70 dark:text-emerald-100" },
  unknown: { label: "?", color: "bg-slate-200 text-slate-700 dark:bg-slate-700 dark:text-slate-200" },
}));

function driverText(d: DriverInfo | null) {
  if (!d) return tr("kein Treiber", "no driver");
  const parts = [d.provider, d.version, d.date].filter(Boolean).join(" · ");
  return parts || d.inf || "?";
}

function linkSpeed(mbps: number | null) {
  if (mbps === null) return "—";
  return mbps >= 1000 ? `${num(mbps / 1000, mbps % 1000 ? 1 : 0)} Gbit/s` : `${mbps} Mbit/s`;
}

function Pill({ children, color }: { children: ReactNode; color: string }) {
  return <span className={`inline-block rounded-full px-2 py-0.5 text-xs font-medium whitespace-nowrap ${color}`}>{children}</span>;
}

const mutedPill = "bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-300";

function Dot({ on }: { on: boolean }) {
  return <span className={`inline-block h-2 w-2 shrink-0 rounded-full ${on ? "bg-emerald-500" : "bg-slate-400"}`} />;
}

function Tile({ label, value, sub }: { label: string; value: ReactNode; sub?: ReactNode }) {
  return (
    <div className="rounded-xl bg-slate-50 px-4 py-3 dark:bg-slate-800/60">
      <div className="label">{label}</div>
      <div className="value mt-0.5 truncate">{value}</div>
      {sub && <div className="mt-0.5 truncate text-xs text-slate-500">{sub}</div>}
    </div>
  );
}

function Section({ title, children, aside }: { title: string; children: ReactNode; aside?: ReactNode }) {
  return (
    <div>
      <div className="mb-2 flex items-baseline justify-between gap-2">
        <div className="label">{title}</div>
        {aside && <div className="text-xs text-slate-500">{aside}</div>}
      </div>
      {children}
    </div>
  );
}

/** Screen drawn in the monitor's aspect ratio with the mode inside */
function MonitorTile({ m }: { m: DockMonitor }) {
  const ratio = m.width && m.height ? m.width / m.height : 16 / 9;
  const h = 64;
  const w = Math.min(Math.max(h * ratio, 80), 150);
  return (
    <div className="flex items-center gap-4 rounded-xl border border-slate-200 p-3 dark:border-slate-700">
      <div className="flex shrink-0 flex-col items-center" style={{ width: 150 }}>
        <div
          className="flex flex-col items-center justify-center rounded-md border-2 border-slate-700 bg-gradient-to-br from-sky-500 to-indigo-600 text-white shadow-inner dark:border-slate-400"
          style={{ width: w, height: h }}
        >
          <div className="text-xs font-semibold tabular-nums">
            {m.width && m.height ? `${m.width}×${m.height}` : "?"}
          </div>
          {m.refreshHz !== null && <div className="text-[10px] opacity-80 tabular-nums">{num(m.refreshHz, 0, "Hz")}</div>}
        </div>
        <div className="h-2 w-1.5 bg-slate-700 dark:bg-slate-400" />
        <div className="h-1 w-8 rounded-full bg-slate-700 dark:bg-slate-400" />
      </div>
      <div className="min-w-0 space-y-1">
        <div className="truncate font-medium">{m.name}</div>
        <div className="text-xs text-slate-500">{m.manufacturer ?? tr("Hersteller unbekannt", "unknown maker")}</div>
        <div className="flex flex-wrap gap-1">
          <Pill color={mutedPill}>{outputLabel[m.output]}</Pill>
          {m.likely && (
            <Pill color="bg-amber-100 text-amber-800 dark:bg-amber-900/50 dark:text-amber-200">
              {tr("vermutlich hier", "probably here")}
            </Pill>
          )}
        </div>
      </div>
    </div>
  );
}

function NetworkTile({ n }: { n: DockNetwork }) {
  const rows: [string, string][] = [
    [tr("Verbindung", "Connection"), n.connection ?? "?"],
    ["IPv4", n.ipv4.join(", ") || "—"],
    ["MAC", n.mac ?? "?"],
    [tr("Treiber", "Driver"), driverText(n.driver)],
  ];
  return (
    <div className="rounded-xl border border-slate-200 p-4 dark:border-slate-700">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex min-w-0 items-center gap-2">
          <Dot on={n.up} />
          <span className="truncate font-medium">{n.name}</span>
        </div>
        <div className="text-lg font-semibold tabular-nums">
          {n.up ? linkSpeed(n.speedMbps) : <span className="text-sm font-normal text-slate-500">{tr("kein Kabel", "no cable")}</span>}
        </div>
      </div>
      <dl className="mt-3 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
        {rows.map(([k, v]) => (
          <div key={k} className="contents">
            <dt className="text-slate-500">{k}</dt>
            <dd className="truncate tabular-nums">{v}</dd>
          </div>
        ))}
      </dl>
    </div>
  );
}

function DeviceRow({ x }: { x: DockDevice }) {
  return (
    <li className="flex items-center gap-3 py-2">
      <div className="w-24 shrink-0">
        <Pill color={mutedPill}>{x.kind}</Pill>
      </div>
      <div className="min-w-0 flex-1">
        <div className="truncate text-sm font-medium">
          {x.name}
          {x.problem !== null && <span className="ml-2 text-xs text-red-600">Code {x.problem}</span>}
        </div>
        <div className="truncate text-xs text-slate-500">{driverText(x.driver)}</div>
      </div>
      {x.speed && <Pill color={speedStyle[x.speed].color}>{speedStyle[x.speed].label}</Pill>}
    </li>
  );
}

function DeviceList({ title, items }: { title: string; items: DockDevice[] }) {
  if (!items.length) return null;
  return (
    <Section title={title} aside={items.length}>
      <ul className="divide-y divide-slate-100 dark:divide-slate-800">
        {items.map((x, i) => (
          <DeviceRow key={i} x={x} />
        ))}
      </ul>
    </Section>
  );
}

function DockCard({ d, onCopy }: { d: Dock; onCopy: () => void }) {
  const p = d.power;
  const kind = kindStyle[d.kind];
  const net = d.network[0];
  const builtIn = d.devices.filter((x) => x.builtIn);
  const plugged = d.devices.filter((x) => !x.builtIn);
  return (
    <section className="card space-y-5">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-2">
            <h2 className="text-xl font-semibold">{d.name}</h2>
            <Pill color={kind.color}>{kind.label}</Pill>
          </div>
          <div className="mt-1 text-sm text-slate-500">
            {[d.vendor, d.firmware && `Firmware ${d.firmware}`].filter(Boolean).join(" · ") || tr("Hersteller unbekannt", "unknown vendor")}
          </div>
        </div>
        <Button onClick={onCopy}>{tr("Bericht kopieren", "Copy report")}</Button>
      </div>

      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <Tile
          label={tr("Anschluss", "Port")}
          value={d.slotLabel ?? "?"}
          sub={d.slotGuessed ? tr("vermutet", "assumed") : d.slotLabel ? tr("erkannt", "detected") : tr("unbekannt", "unknown")}
        />
        <Tile
          label={tr("Laden", "Charging")}
          value={p ? num(p.powerW, 1, "W") : "—"}
          sub={
            p
              ? p.chargesLaptop
                ? `${tr("Dock lädt Laptop", "dock charges laptop")}${p.maxPowerW ? ` · max ${num(p.maxPowerW, 0, "W")}` : ""}`
                : tr("Laptop versorgt Dock", "laptop powers dock")
              : tr("keine PD-Daten", "no PD data")
          }
        />
        <Tile
          label={tr("Monitore", "Monitors")}
          value={d.monitors.length}
          sub={d.monitors.map((m) => m.name).join(", ") || tr("keine", "none")}
        />
        <Tile
          label={tr("Netzwerk", "Network")}
          value={net ? (net.up ? linkSpeed(net.speedMbps) : tr("getrennt", "unplugged")) : "—"}
          sub={net ? (net.ipv4[0] ?? net.connection ?? net.name) : tr("kein Netzwerkchip", "no network chip")}
        />
      </div>

      {d.hints.length > 0 && (
        <div className="space-y-2">
          {d.hints.map((h, i) => (
            <Notice key={i} tone={h.severity === "warning" ? "warn" : "info"}>
              {h.message}
            </Notice>
          ))}
        </div>
      )}

      {d.monitors.length > 0 && (
        <Section title={tr("Monitore", "Monitors")}>
          <div className="grid grid-cols-1 gap-3 xl:grid-cols-2">
            {d.monitors.map((m, i) => (
              <MonitorTile key={i} m={m} />
            ))}
          </div>
        </Section>
      )}

      {p && (
        <Section title={tr("Stromversorgung", "Power")} aside={d.pdPort !== null ? `PD-Port ${d.pdPort}` : undefined}>
          <div className="flex flex-wrap gap-x-6 gap-y-1 text-sm">
            <span>
              <span className="text-slate-500">{tr("Vertrag", "Contract")} </span>
              <span className="tabular-nums">
                {num(p.voltageV, 1, "V")} × {num(p.currentA, 2, "A")}
              </span>
            </span>
            {p.maxPowerW !== null && (
              <span>
                <span className="text-slate-500">{tr("max. angeboten", "max offered")} </span>
                <span className="tabular-nums">{num(p.maxPowerW, 0, "W")}</span>
              </span>
            )}
            <span>
              <span className="text-slate-500">EPR </span>
              {p.eprActive ? tr("aktiv", "active") : tr("nein", "no")}
            </span>
          </div>
        </Section>
      )}

      {d.network.length > 0 && (
        <Section title={tr("Netzwerk", "Network")}>
          <div className="grid grid-cols-1 gap-3 xl:grid-cols-2">
            {d.network.map((n, i) => (
              <NetworkTile key={i} n={n} />
            ))}
          </div>
        </Section>
      )}

      <div className="grid grid-cols-1 gap-5 xl:grid-cols-2">
        <DeviceList title={tr("Angesteckt", "Plugged in")} items={plugged} />
        <DeviceList title={tr("Im Dock verbaut", "Built into the dock")} items={builtIn} />
      </div>

      <details className="rounded-xl bg-slate-50 px-4 py-3 text-sm dark:bg-slate-800/60">
        <summary className="label cursor-pointer select-none">
          {tr(`Alle Treiber (${d.drivers.length} Einträge)`, `All drivers (${d.drivers.length} entries)`)}
        </summary>
        <div className="mt-2 overflow-x-auto">
          <table className="w-full text-xs">
            <tbody>
              {d.drivers.map((r, i) => (
                <tr key={i} className="border-t border-slate-200 align-top dark:border-slate-700">
                  <td className="py-1" style={{ paddingLeft: `${r.depth * 12}px` }}>
                    <span className={r.started ? "" : "text-slate-400"}>{r.name}</span>
                    {r.problem !== null && <span className="text-red-600"> · Code {r.problem}</span>}
                  </td>
                  <td className="px-2 py-1 text-slate-500">{r.class ?? "—"}</td>
                  <td className="px-2 py-1 font-mono text-slate-500">{r.hwId ?? "—"}</td>
                  <td className="py-1 text-slate-600 dark:text-slate-300">
                    {driverText(r.driver)}
                    {r.driver?.inf && <span className="text-slate-400"> · {r.driver.inf}</span>}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </details>
    </section>
  );
}

export default function DockPage() {
  const [report, setReport] = useState<DockReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [flash, setFlash] = useFlash();

  useEffect(() => {
    let alive = true;
    let timer: number | undefined;
    const load = () =>
      getDock()
        .then((r) => {
          if (!alive) return;
          setReport(r);
          setError(null);
        })
        .catch((e) => alive && setError(String(e)))
        .finally(() => {
          if (alive) timer = window.setTimeout(load, POLL_MS);
        });
    load();
    return () => {
      alive = false;
      window.clearTimeout(timer);
    };
  }, []);

  const copy = () =>
    getDockText()
      .then((t) => navigator.clipboard.writeText(t))
      .then(() => setFlash(() => tr("Bericht kopiert", "Report copied")))
      .catch((e) => setFlash(String(e), true));

  if (error && !report) return <Notice tone="error">{error}</Notice>;
  if (!report) return <div className="text-slate-400">{tr("Lese Geräte…", "Reading devices…")}</div>;

  return (
    <div className="space-y-4">
      {!report.supported && (
        <Notice tone="info">
          {tr("Die Dock-Erkennung gibt es bisher nur unter Windows.", "Dock detection is available on Windows only so far.")}
        </Notice>
      )}
      {report.supported && report.docks.length === 0 && (
        <Card title={tr("Kein Dock erkannt", "No dock detected")} actions={<Button onClick={copy}>{tr("Bericht kopieren", "Copy report")}</Button>}>
          <p className="text-sm text-slate-500">
            {tr(
              "Docks und USB-Hubs erscheinen hier, sobald sie angesteckt sind. Die Seite liest alle 3 s neu, solange sie offen ist.",
              "Docks and USB hubs show up here once they are plugged in. The page reads again every 3 s while it is open.",
            )}
          </p>
        </Card>
      )}
      {report.docks.map((d) => (
        <DockCard key={d.id} d={d} onCopy={copy} />
      ))}
      {report.otherMonitors.length > 0 && (
        <Card title={tr("Weitere Monitore", "Other monitors")}>
          <p className="mb-3 text-xs text-slate-500">
            {tr(
              "Keinem Dock eindeutig zuzuordnen (z. B. über eine HDMI-/DisplayPort-Karte oder mehrere mögliche Docks).",
              "Not clearly tied to a dock (e.g. through an HDMI/DisplayPort card or several possible docks).",
            )}
          </p>
          <div className="grid grid-cols-1 gap-3 xl:grid-cols-2">
            {report.otherMonitors.map((m, i) => (
              <MonitorTile key={i} m={m} />
            ))}
          </div>
        </Card>
      )}
      <Toast msg={flash} />
    </div>
  );
}
