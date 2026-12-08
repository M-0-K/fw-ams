import { useEffect, useState } from "react";
import type { Snapshot } from "../bindings/Snapshot";
import type { Slot } from "../bindings/Slot";
import type { PdPort } from "../bindings/PdPort";
import { forgetCards, pdRenegotiate } from "../api";
import LaptopDiagram from "../components/LaptopDiagram";
import { Button, ConfirmButton, Notice } from "../components/ui";
import { cardStyle, num } from "../format";
import { describe, flow, isSilent, lastSeen } from "../slots";
import { localized, tr } from "../i18n";
import type { Confidence } from "../bindings/Confidence";
import type { Partner } from "../bindings/Partner";

const confidenceLabel: Record<Confidence, string> = localized(() => ({
  certain: tr("sicher erkannt", "detected for sure"),
  likely: tr("vermutet", "assumed"),
  remembered: tr("gemerkt – meldet sich gerade nicht", "remembered – not reporting right now"),
  unknown: tr("unklar", "unclear"),
}));

const partnerLabel: Record<Partner, string> = localized(() => ({
  nothing: tr("nichts", "nothing"),
  sink: tr("Verbraucher", "power sink"),
  source: tr("Stromquelle", "power source"),
  debugAccessory: tr("Debug-Zubehör", "debug accessory"),
  audioAccessory: tr("Audio-Zubehör", "audio accessory"),
  poweredAccessory: tr("Zubehör (versorgt)", "accessory (powered)"),
  unknown: tr("unbekannt", "unknown"),
}));

function yesNo(v: boolean | null) {
  return v === null ? "?" : v ? tr("ja", "yes") : tr("nein", "no");
}

function Rows({ rows }: { rows: [string, string][] }) {
  return (
    <table className="w-full text-sm">
      <tbody>
        {rows.map(([k, v]) => (
          <tr key={k} className="border-b border-slate-100 last:border-0 dark:border-slate-800">
            <td className="py-1 text-slate-500">{k}</td>
            <td className="py-1 text-right font-medium tabular-nums">{v}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function PortTable({ port: p }: { port: PdPort }) {
  return (
    <div>
      <div className="label mb-1">{tr(`USB-C PD-Port ${p.index}`, `USB-C PD port ${p.index}`)}</div>
      <Rows
        rows={[
          [tr("Gegenstelle", "Partner"), partnerLabel[p.partner]],
          [
            tr("Stromrolle", "Power role"),
            p.powerRole === "sink"
              ? tr("Laptop lädt", "laptop charges")
              : p.powerRole === "source"
                ? tr("Laptop versorgt", "laptop supplies")
                : "—",
          ],
          [tr("Spannung / Strom", "Voltage / current"), `${num(p.voltageV, 2, "V")} / ${num(p.currentA, 2, "A")}`],
          [tr("Leistung", "Power"), num(p.powerW, 1, "W")],
        ]}
      />
    </div>
  );
}

function PortRaw({ port: p }: { port: PdPort }) {
  return (
    <Rows
      rows={[
        [
          tr("Datenrolle", "Data role"),
          p.dataRole === "host" ? "Host (DFP)" : p.dataRole === "device" ? tr("Gerät (UFP)", "Device (UFP)") : "—",
        ],
        [tr("PD-Vertrag", "PD contract"), yesNo(p.pdContract)],
        ["Max. (Partner)", num(p.maxPowerW, 0, "W")],
        ["VCONN", p.vconn ? tr("an", "on") : tr("aus", "off")],
        [
          "EPR",
          p.eprActive ? tr("aktiv", "active") : p.eprSupported ? tr("unterstützt", "supported") : tr("nein", "no"),
        ],
        ["DP Alt Mode", p.dpAltMode ? tr("aktiv", "active") : tr("nein", "no")],
      ]}
    />
  );
}

/** Below this charge the backend refuses a reset of the controller that powers the laptop */
const MIN_SOC_WHILE_CHARGING = 20;

function contract(p: PdPort) {
  if (p.partner === "nothing") return tr("nichts angeschlossen", "nothing connected");
  const epr = p.eprActive ? " · EPR" : "";
  return `${num(p.voltageV, 1, "V")} × ${num(p.currentA, 2, "A")} = ${num(p.powerW, 1, "W")}${epr}`;
}

/** "Renegotiate USB-PD" (#8): resets the PD controller of this port and its neighbour */
function Renegotiate({ s, port }: { s: Snapshot; port: PdPort }) {
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<{ ports?: PdPort[]; error?: string } | null>(null);
  // Same pairs as the backend: 0/1 right, 2/3 left
  const neighbourIndex = port.index <= 3 ? port.index ^ 1 : null;
  const neighbour = s.ports.find((p) => p.index === neighbourIndex);
  const labelOf = (index: number) =>
    s.slots.find((x) => x.pdPort === index)?.location.label ?? `${tr("PD-Port", "PD port")} ${index}`;
  const charging = [port.index, neighbourIndex].includes(s.charger.port);
  const soc = s.battery?.socPercent ?? null;
  const blocked = charging && (soc === null || soc < MIN_SOC_WHILE_CHARGING);

  const run = () => {
    setBusy(true);
    setResult(null);
    pdRenegotiate(port.index)
      .then((ports) => setResult({ ports }))
      .catch((e) => setResult({ error: String(e) }))
      .finally(() => setBusy(false));
  };

  if (neighbourIndex === null) return null;
  return (
    <div className="space-y-2">
      <div className="flex flex-wrap items-center gap-2">
        <ConfirmButton
          disabled={busy || blocked}
          confirmLabel={tr("Neu aushandeln", "Renegotiate")}
          question={tr(
            `Setzt den PD-Controller von „${labelOf(port.index)}“ und „${labelOf(neighbourIndex)}“ zurück. Laden, Display und USB-Geräte an beiden Ports fallen für ein paar Sekunden aus.`,
            `Resets the PD controller of "${labelOf(port.index)}" and "${labelOf(neighbourIndex)}". Charging, displays and USB devices on both ports drop out for a few seconds.`,
          )}
          onConfirm={run}
        >
          {busy ? tr("Handelt neu aus …", "Renegotiating …") : tr("PD neu aushandeln", "Renegotiate PD")}
        </ConfirmButton>
        <span className="text-xs text-slate-500">
          {tr(
            "Experimentell – wie Ab- und wieder Anstecken. Hilft, wenn ein Netzteil oder Dock mit zu wenig Leistung hängen bleibt.",
            "Experimental – like unplugging and plugging in again. Helps when a charger or dock gets stuck with too little power.",
          )}
        </span>
      </div>
      {neighbour && neighbour.partner !== "nothing" && (
        <div className="text-xs text-amber-600 dark:text-amber-400">
          {tr(
            `Am Nachbarport „${labelOf(neighbourIndex)}“ hängt ebenfalls etwas – es wird mit getrennt.`,
            `Something is connected to the neighbouring port "${labelOf(neighbourIndex)}" as well – it gets disconnected too.`,
          )}
        </div>
      )}
      {blocked && (
        <Notice tone="warn">
          {tr(
            `Gesperrt: Der Laptop wird über diesen PD-Controller versorgt und der Akku hat unter ${MIN_SOC_WHILE_CHARGING} %.`,
            `Blocked: the laptop is powered through this PD controller and the battery is below ${MIN_SOC_WHILE_CHARGING} %.`,
          )}
        </Notice>
      )}
      {result?.error && <Notice tone="error">{result.error}</Notice>}
      {result?.ports && (
        <Notice tone="info">
          <div className="font-medium">{tr("Neu ausgehandelt:", "Renegotiated:")}</div>
          {result.ports.map((p) => (
            <div key={p.index} className="tabular-nums">
              {labelOf(p.index)}: {contract(p)}
            </div>
          ))}
        </Notice>
      )}
    </div>
  );
}

function SlotDetail({ s, slot, port, advanced }: { s: Snapshot; slot: Slot; port?: PdPort; advanced: boolean }) {
  const c = slot.capabilities;
  const f = flow(port);
  const hasPartner = port && port.partner !== "nothing";
  return (
    <div className="space-y-4">
      <div>
        <div className="label">
          Slot {slot.number} · {slot.location.label}
          {slot.pdPort !== null && ` · ${tr("PD-Port", "PD port")} ${slot.pdPort}`}
        </div>
        <h3 className="text-2xl font-bold">{slot.card.name}</h3>
        <div className="mt-1 flex flex-wrap items-center gap-2 text-sm">
          <span className="font-medium">{describe(slot, port)}</span>
          {f && (
            <span
              className={`rounded-full px-2 py-0.5 text-xs font-semibold tabular-nums ${
                f.dir === "in"
                  ? "bg-emerald-100 text-emerald-700 dark:bg-emerald-950 dark:text-emerald-300"
                  : "bg-sky-100 text-sky-700 dark:bg-sky-950 dark:text-sky-300"
              }`}
            >
              {f.dir === "in" ? "↓" : "↑"} {f.upTo && "≤ "}
              {num(f.watts, f.watts < 10 ? 1 : 0, "W")}
            </span>
          )}
        </div>
        <div className="flex flex-wrap items-center gap-x-2 text-xs text-slate-500">
          <span>
            {confidenceLabel[slot.card.confidence]}
            {slot.card.usbId && ` · USB ${slot.card.usbId}`}
            {slot.card.rememberedMs !== null &&
              ` · ${tr("zuletzt sicher erkannt", "last detected for sure")} ${lastSeen(slot.card.rememberedMs)}`}
          </span>
        </div>
      </div>

      {slot.hints.length > 0 && (
        <div className="space-y-2">
          {slot.hints.map((h, i) => (
            <Notice key={i} tone={h.severity === "warning" ? "error" : "info"}>
              {h.message}
            </Notice>
          ))}
        </div>
      )}
      {slot.card.rememberedMs !== null && (
        <div className="flex flex-wrap items-center gap-2 text-sm">
          <Button onClick={() => forgetCards(slot.number).catch(() => {})}>{tr("Slot vergessen", "Forget slot")}</Button>
          <span className="text-xs text-slate-500">
            {tr("Danach zeigt der Slot nur noch, was sich gerade meldet.", "The slot then only shows what is reporting right now.")}
          </span>
        </div>
      )}

      <div>
        <div className="label mb-1">{tr("Aktive Protokolle", "Active protocols")}</div>
        {slot.protocols.length ? (
          <ul className="space-y-1 text-sm">
            {slot.protocols.map((p) => (
              <li key={p} className="flex gap-2">
                <span className="text-accent">●</span>
                {p}
              </li>
            ))}
          </ul>
        ) : (
          <div className="text-sm text-slate-400">{tr("nichts aktiv", "nothing active")}</div>
        )}
      </div>

      {slot.card.features.length > 0 && (
        <div>
          <div className="label mb-1">{tr("Was die Karte kann", "What the card can do")}</div>
          <ul className="list-inside list-disc space-y-1 text-sm text-slate-600 dark:text-slate-300">
            {slot.card.features.map((f) => (
              <li key={f}>{f}</li>
            ))}
          </ul>
        </div>
      )}

      <div>
        <div className="label mb-1">
          {tr("Was der Slot kann", "What the slot can do")}{" "}
          {!c.verified && <span className="normal-case">{tr("(nicht verifiziert)", "(not verified)")}</span>}
        </div>
        <div className="grid grid-cols-4 gap-2 text-center text-sm">
          {[
            ["USB4", yesNo(c.usb4)],
            ["max.", c.maxGbps !== null ? `${c.maxGbps} Gbit/s` : "?"],
            ["Display", yesNo(c.display)],
            [tr("Laden", "Charging"), yesNo(c.charging)],
          ].map(([k, v]) => (
            <div key={k} className="rounded-lg bg-slate-100 p-2 dark:bg-slate-800">
              <div className="text-xs text-slate-500">{k}</div>
              <div className="font-semibold">{v}</div>
            </div>
          ))}
        </div>
      </div>

      {port &&
        (hasPartner ? (
          <>
            <PortTable port={port} />
            {advanced && <Renegotiate s={s} port={port} />}
          </>
        ) : (
          <div className="text-sm text-slate-500">
            {tr(
              `USB-C PD-Port ${port.index}: keine Gegenstelle – kein Strom- oder Datenfluss.`,
              `USB-C PD port ${port.index}: no partner – no power or data flow.`,
            )}
          </div>
        ))}

      {(hasPartner || slot.devices.length > 0) && (
        <details className="text-sm">
          <summary className="label cursor-pointer select-none">{tr("Technische Details", "Technical details")}</summary>
          <div className="mt-2 space-y-3">
            {hasPartner && <PortRaw port={port} />}
            {slot.devices.length > 0 && (
              <div>
                <div className="label mb-1">{tr("USB-Geräte", "USB devices")}</div>
                {slot.devices.map((d) => (
                  <div key={d.id + d.rootPort}>
                    {d.product ?? d.id}{" "}
                    <span className="text-slate-500">
                      ({d.id}, {d.rootPort}, USB {d.usbVersion})
                    </span>
                  </div>
                ))}
              </div>
            )}
          </div>
        </details>
      )}
    </div>
  );
}

export default function Ports({ s, initialSlot, advanced }: { s: Snapshot; initialSlot?: number; advanced: boolean }) {
  const [selected, setSelected] = useState<number>(() => {
    if (initialSlot !== undefined) return initialSlot;
    const interesting = s.slots.find((x) => x.card.kind !== "emptyOrPassive");
    return (interesting ?? s.slots[0])?.number ?? 1;
  });
  // Jumping here from the overview or flyout while this page is already open
  useEffect(() => {
    if (initialSlot !== undefined) setSelected(initialSlot);
  }, [initialSlot]);
  const slot = s.slots.find((x) => x.number === selected) ?? s.slots[0];
  const port = s.ports.find((p) => p.index === slot?.pdPort);

  return (
    <div className="grid grid-cols-1 gap-4 lg:grid-cols-[auto_1fr]">
      <section className="card flex flex-col items-center justify-center gap-4">
        <LaptopDiagram slots={s.slots} selected={selected} onSelect={setSelected} />
        <div className="w-full max-w-sm space-y-1">
          {s.slots.map((x) => (
            <button
              key={x.number}
              onClick={() => setSelected(x.number)}
              className={`flex w-full items-center gap-3 rounded-lg px-2 py-1 text-left text-sm transition ${
                x.number === selected ? "bg-accent/10" : "hover:bg-slate-100 dark:hover:bg-slate-800"
              }`}
            >
              <span
                className={`w-12 shrink-0 rounded-md py-0.5 text-center text-[11px] font-bold ${cardStyle[x.card.kind].color} ${
                  isSilent(x) ? "opacity-60" : ""
                }`}
              >
                {cardStyle[x.card.kind].short}
              </span>
              <span className="w-28 shrink-0 text-xs text-slate-500">{x.location.label}</span>
              <span className="truncate">{describe(x, s.ports.find((p) => p.index === x.pdPort))}</span>
            </button>
          ))}
        </div>
        <p className="max-w-xs text-center text-xs text-slate-500">
          {tr(
            "„?“ = aus dem Port-Status abgeleitet, „↺“ = gemerkt (meldet sich gerade nicht), roter Punkt = Warnung.",
            "\"?\" = derived from the port state, \"↺\" = remembered (not reporting right now), red dot = warning.",
          )}
        </p>
      </section>
      <section className="card">{slot ? <SlotDetail s={s} slot={slot} port={port} advanced={advanced} /> : tr("Keine Slots", "No slots")}</section>
    </div>
  );
}
