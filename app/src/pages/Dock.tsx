import { useEffect, useState } from "react";
import { getDock, getDockText } from "../api";
import type { Dock } from "../bindings/Dock";
import type { DockKind } from "../bindings/DockKind";
import type { DockReport } from "../bindings/DockReport";
import type { DockMonitor } from "../bindings/DockMonitor";
import type { DriverInfo } from "../bindings/DriverInfo";
import type { MonitorOutput } from "../bindings/MonitorOutput";
import type { UsbSpeed } from "../bindings/UsbSpeed";
import { Button, Card, Notice, Toast, useFlash } from "../components/ui";
import { num } from "../format";
import { localized, tr } from "../i18n";

/** The page reads the OS each time (a few hundred ms): poll slowly and only while open */
const POLL_MS = 3000;

const kindLabel: Record<DockKind, string> = localized(() => ({
  thunderbolt: "Thunderbolt",
  usb4: "USB4",
  usbC: tr("USB-C (DisplayPort Alt Mode)", "USB-C (DisplayPort Alt Mode)"),
  displayLink: "DisplayLink",
  hub: tr("USB-Hub", "USB hub"),
}));

const outputLabel: Record<MonitorOutput, string> = localized(() => ({
  internal: tr("intern", "internal"),
  displayPort: "DisplayPort",
  displayPortTunnel: tr("DisplayPort über USB4/Thunderbolt", "DisplayPort over USB4/Thunderbolt"),
  hdmi: "HDMI",
  dvi: "DVI",
  indirect: tr("über USB (DisplayLink o. ä.)", "over USB (DisplayLink or similar)"),
  wireless: tr("kabellos", "wireless"),
  other: tr("unbekannt", "unknown"),
}));

const speedLabel: Record<UsbSpeed, string> = localized(() => ({
  low: "USB 1.0 (1,5 Mbit/s)",
  full: "USB 1.1 (12 Mbit/s)",
  high: "USB 2.0 (480 Mbit/s)",
  super: "USB 3 (5 Gbit/s)",
  superPlus: "USB 3 (10+ Gbit/s)",
  unknown: "?",
}));

function driverText(d: DriverInfo | null) {
  if (!d) return tr("kein Treiber", "no driver");
  const parts = [d.provider, d.version, d.date].filter(Boolean).join(" · ");
  return parts || d.inf || "?";
}

function Rows({ rows }: { rows: [string, string][] }) {
  return (
    <table className="w-full text-sm">
      <tbody>
        {rows.map(([k, v]) => (
          <tr key={k} className="border-b border-slate-100 last:border-0 dark:border-slate-800">
            <td className="py-1 pr-4 text-slate-500">{k}</td>
            <td className="py-1 text-right font-medium tabular-nums">{v}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function MonitorRow({ m }: { m: DockMonitor }) {
  const mode =
    m.width && m.height
      ? `${m.width} × ${m.height}${m.refreshHz ? ` @ ${num(m.refreshHz, 0, "Hz")}` : ""}`
      : tr("Auflösung unbekannt", "resolution unknown");
  return (
    <div className="flex flex-wrap items-baseline justify-between gap-2 border-b border-slate-100 py-1 text-sm last:border-0 dark:border-slate-800">
      <span className="font-medium">
        {m.name}
        {m.manufacturer && !m.name.toLowerCase().includes(m.manufacturer.toLowerCase()) && (
          <span className="text-slate-500"> · {m.manufacturer}</span>
        )}
        {m.likely && <span className="text-xs text-slate-500"> ({tr("vermutet", "assumed")})</span>}
      </span>
      <span className="tabular-nums text-slate-600 dark:text-slate-300">
        {mode} · {outputLabel[m.output]}
      </span>
    </div>
  );
}

function DockCard({ d }: { d: Dock }) {
  const p = d.power;
  const slot = d.slotLabel
    ? `${d.slotLabel}${d.slotGuessed ? ` (${tr("vermutet", "assumed")})` : ""}`
    : tr("unbekannt", "unknown");
  const builtIn = d.devices.filter((x) => x.builtIn);
  const plugged = d.devices.filter((x) => !x.builtIn);
  return (
    <Card
      title={
        <span>
          {d.name} <span className="text-sm font-normal text-slate-500">· {kindLabel[d.kind]}</span>
        </span>
      }
    >
      <div className="space-y-4">
        {d.hints.length > 0 && (
          <div className="space-y-2">
            {d.hints.map((h, i) => (
              <Notice key={i} tone={h.severity === "warning" ? "warn" : "info"}>
                {h.message}
              </Notice>
            ))}
          </div>
        )}

        <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
          <div>
            <div className="label mb-1">{tr("Anschluss", "Connection")}</div>
            <Rows
              rows={[
                [tr("Slot", "Slot"), slot],
                [tr("Hersteller", "Vendor"), d.vendor ?? "?"],
                ["Firmware", d.firmware ?? "?"],
              ]}
            />
          </div>
          <div>
            <div className="label mb-1">{tr("Laden", "Charging")}</div>
            {p ? (
              <Rows
                rows={[
                  [
                    tr("Richtung", "Direction"),
                    p.chargesLaptop
                      ? tr("Dock lädt den Laptop", "dock charges the laptop")
                      : tr("Laptop versorgt das Dock", "laptop powers the dock"),
                  ],
                  [tr("Leistung", "Power"), `${num(p.voltageV, 1, "V")} × ${num(p.currentA, 2, "A")} = ${num(p.powerW, 1, "W")}`],
                  [tr("Max. angeboten", "Max. offered"), num(p.maxPowerW, 0, "W")],
                  ["EPR", p.eprActive ? tr("aktiv", "active") : tr("nein", "no")],
                ]}
              />
            ) : (
              <div className="text-sm text-slate-500">
                {tr("Kein USB-C-Port zugeordnet – Ladedaten unbekannt.", "No USB-C port assigned – charging data unknown.")}
              </div>
            )}
          </div>
        </div>

        <div>
          <div className="label mb-1">{tr("Monitore", "Monitors")}</div>
          {d.monitors.length ? (
            d.monitors.map((m, i) => <MonitorRow key={i} m={m} />)
          ) : (
            <div className="text-sm text-slate-400">{tr("keine", "none")}</div>
          )}
        </div>

        {d.network.length > 0 && (
          <div>
            <div className="label mb-1">{tr("Netzwerk", "Network")}</div>
            {d.network.map((n, i) => (
              <Rows
                key={i}
                rows={[
                  [n.name, n.up ? tr("verbunden", "connected") : tr("kein Kabel / getrennt", "no cable / disconnected")],
                  [
                    tr("Geschwindigkeit", "Speed"),
                    n.speedMbps === null
                      ? "—"
                      : n.speedMbps >= 1000
                        ? `${num(n.speedMbps / 1000, n.speedMbps % 1000 ? 1 : 0)} Gbit/s`
                        : `${n.speedMbps} Mbit/s`,
                  ],
                  [tr("Verbindung", "Connection"), n.connection ?? "?"],
                  ["IPv4", n.ipv4.join(", ") || "—"],
                  ["MAC", n.mac ?? "?"],
                  [tr("Treiber", "Driver"), driverText(n.driver)],
                ]}
              />
            ))}
          </div>
        )}

        <div>
          <div className="label mb-1">{tr("Geräte", "Devices")}</div>
          <table className="w-full text-sm">
            <thead>
              <tr className="text-left text-xs text-slate-500">
                <th className="py-1 font-normal">{tr("Gerät", "Device")}</th>
                <th className="py-1 font-normal">{tr("Art", "Type")}</th>
                <th className="py-1 font-normal">{tr("Geschwindigkeit", "Speed")}</th>
                <th className="py-1 font-normal">{tr("Treiber", "Driver")}</th>
              </tr>
            </thead>
            <tbody>
              {[...plugged, ...builtIn].map((x, i) => (
                <tr key={i} className="border-t border-slate-100 dark:border-slate-800">
                  <td className="py-1">
                    {x.name}
                    {x.builtIn && <span className="text-xs text-slate-500"> · {tr("im Dock", "built in")}</span>}
                    {x.problem !== null && <span className="text-xs text-red-600"> · Code {x.problem}</span>}
                  </td>
                  <td className="py-1 text-slate-600 dark:text-slate-300">{x.kind}</td>
                  <td className="py-1 tabular-nums text-slate-600 dark:text-slate-300">
                    {x.speed ? speedLabel[x.speed] : "—"}
                  </td>
                  <td className="py-1 text-slate-600 dark:text-slate-300">{driverText(x.driver)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>

        <details className="text-sm">
          <summary className="label cursor-pointer select-none">
            {tr(`Alle Treiber (${d.drivers.length} Einträge)`, `All drivers (${d.drivers.length} entries)`)}
          </summary>
          <div className="mt-2 overflow-x-auto">
            <table className="w-full text-xs">
              <tbody>
                {d.drivers.map((r, i) => (
                  <tr key={i} className="border-t border-slate-100 align-top dark:border-slate-800">
                    <td className="py-1" style={{ paddingLeft: `${r.depth * 12}px` }}>
                      <span className={r.started ? "" : "text-slate-400"}>{r.name}</span>
                      {r.problem !== null && <span className="text-red-600"> · Code {r.problem}</span>}
                    </td>
                    <td className="py-1 px-2 text-slate-500">{r.class ?? "—"}</td>
                    <td className="py-1 px-2 font-mono text-slate-500">{r.hwId ?? "—"}</td>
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
      </div>
    </Card>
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
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="text-sm text-slate-500">
          {tr(
            "Alles hinter einem USB-C-Slot: Monitore, Netzwerk, USB-Geräte und ihre Treiber. Wird alle 3 s neu gelesen, solange die Seite offen ist.",
            "Everything behind a USB-C slot: monitors, network, USB devices and their drivers. Read again every 3 s while this page is open.",
          )}
        </p>
        <Button onClick={copy}>{tr("Bericht kopieren", "Copy report")}</Button>
      </div>
      {!report.supported && (
        <Notice tone="info">
          {tr("Die Dock-Erkennung gibt es bisher nur unter Windows.", "Dock detection is available on Windows only so far.")}
        </Notice>
      )}
      {report.supported && report.docks.length === 0 && (
        <Notice tone="info">
          {tr(
            "Kein Dock erkannt. Docks und USB-Hubs erscheinen hier, sobald sie angesteckt sind.",
            "No dock detected. Docks and USB hubs show up here once they are plugged in.",
          )}
        </Notice>
      )}
      {report.docks.map((d) => (
        <DockCard key={d.id} d={d} />
      ))}
      {report.otherMonitors.length > 0 && (
        <Card title={tr("Weitere Monitore", "Other monitors")}>
          <p className="mb-2 text-xs text-slate-500">
            {tr(
              "Keinem Dock eindeutig zuzuordnen (z. B. über eine HDMI-/DisplayPort-Karte oder mehrere mögliche Docks).",
              "Not clearly tied to a dock (e.g. through an HDMI/DisplayPort card or several possible docks).",
            )}
          </p>
          {report.otherMonitors.map((m, i) => (
            <MonitorRow key={i} m={m} />
          ))}
        </Card>
      )}
      <Toast msg={flash} />
    </div>
  );
}
