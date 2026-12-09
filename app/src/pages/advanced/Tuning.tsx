import { setPowerMode, tunerReset, tunerSetConfig } from "../../api";
import type { ParamId } from "../../bindings/ParamId";
import type { PowerMode } from "../../bindings/PowerMode";
import type { ProfileSlot } from "../../bindings/ProfileSlot";
import type { TuneProfile } from "../../bindings/TuneProfile";
import type { TunerConfig } from "../../bindings/TunerConfig";
import type { TunerView } from "../../bindings/TunerView";
import { Row, Switch } from "../../components/controls";
import TuneTable from "../../components/TuneTable";
import { Button, Card, ConfirmButton, Notice } from "../../components/ui";
import { powerModes, slotLabel, type Run } from "./shared";
import { tr } from "../../i18n";

const POWER_IDS: ParamId[] = ["stapmW", "fastW", "slowW", "tctlC", "maxFreqMhz", "boost", "epp"];

/** Presets for the SMU power limits (Framework 13 AI 300 factory modes: 15/25, 25/33, 30/35 W) */
const presets = (): { label: string; desc: string; values: Partial<TuneProfile> }[] => [
  {
    label: tr("Standard", "Default"),
    desc: tr("Firmware entscheidet", "firmware decides"),
    values: { stapmW: null, fastW: null, slowW: null, tctlC: null },
  },
  { label: tr("Leise", "Quiet"), desc: "12 W / 20 W, 85 °C", values: { stapmW: 12, fastW: 20, slowW: 15, tctlC: 85 } },
  { label: tr("Effizienz", "Efficiency"), desc: "15 W / 25 W", values: { stapmW: 15, fastW: 25, slowW: 20, tctlC: null } },
  { label: tr("Ausgeglichen", "Balanced"), desc: "25 W / 33 W", values: { stapmW: 25, fastW: 33, slowW: 30, tctlC: null } },
  { label: tr("Leistung", "Performance"), desc: "30 W / 35 W", values: { stapmW: 30, fastW: 35, slowW: 35, tctlC: null } },
];

/** Unsaved edits of the tuner config, kept by the page so tab switches do not lose them */
export type Draft = {
  value: TunerConfig | null;
  set: (c: TunerConfig | null) => void;
  slot: ProfileSlot | null;
  setSlot: (s: ProfileSlot) => void;
};

export default function Tuning({
  tab,
  view,
  draft,
  busy,
  run,
}: {
  tab: "power" | "voltage";
  view: TunerView;
  draft: Draft;
  busy: boolean;
  run: Run;
}) {
  const st = view.state;
  const config = draft.value ?? st.config;
  const editSlot = draft.slot ?? st.activeSlot;
  const dirty = draft.value !== null && JSON.stringify(draft.value) !== JSON.stringify(st.config);
  const smuReady = st.availability === "ready" || st.availability === "mock";
  const windowsReady = smuReady || st.specs.length > 0;

  const editValue = (id: ParamId, v: number | null) =>
    draft.set({ ...config, [editSlot]: { ...config[editSlot], [id]: v } });
  const apply = () =>
    run(() => tunerSetConfig(config), tr("Übernommen – Status siehe Tabelle", "Applied – see the table for the status")).then(
      (ok) => ok && draft.set(null),
    );

  return (
    <>
      {tab === "power" && <PowerModeCard current={view.powerMode} energySaver={view.energySaver} run={run} />}
      <Card
        title={
          tab === "power"
            ? tr("Powerlimits, Temperatur und Takt", "Power limits, temperature and clock")
            : tr("Spannung (Curve Optimizer)", "Voltage (Curve Optimizer)")
        }
        actions={
          <div className="flex flex-wrap items-center gap-2">
            <Button onClick={() => draft.set(null)} disabled={!dirty || busy}>
              {tr("Verwerfen", "Discard")}
            </Button>
            <ConfirmButton
              question={tr("Alle Profile leeren und die Standardwerte wiederherstellen?", "Clear all profiles and restore the defaults?")}
              disabled={busy || !windowsReady}
              onConfirm={() =>
                run(tunerReset, tr("Alle Werte auf Standard zurückgesetzt", "All values reset to default")).then(() => draft.set(null))
              }
            >
              {tr("Alles auf Standard", "Everything to default")}
            </ConfirmButton>
            <Button variant="primary" onClick={apply} disabled={!dirty || busy || !windowsReady}>
              {tr("Übernehmen", "Apply")}
            </Button>
          </div>
        }
      >
        <SlotPicker active={st.activeSlot} value={editSlot} onChange={draft.setSlot} />
        {tab === "power" && (
          <div className="mb-4 flex flex-wrap gap-2">
            {presets().map((p) => (
              <button
                key={p.label}
                disabled={!smuReady}
                onClick={() => draft.set({ ...config, [editSlot]: { ...config[editSlot], ...p.values } })}
                className="rounded-lg border border-slate-300 px-3 py-1.5 text-left text-sm hover:border-accent disabled:opacity-40 dark:border-slate-600"
              >
                <div className="font-medium">{p.label}</div>
                <div className="text-xs text-slate-500">{p.desc}</div>
              </button>
            ))}
          </div>
        )}
        {tab === "voltage" && <VoltageNotice view={view} />}
        <TuneTable
          ids={tab === "power" ? POWER_IDS : ["coAll"]}
          specs={st.specs}
          params={st.params}
          draft={(id) => config[editSlot][id]}
          saved={(id) => st.config[editSlot][id]}
          editingActive={editSlot === st.activeSlot}
          onChange={editValue}
        />
        <OrderHint profile={config[editSlot]} />
        <div className="mt-4 divide-y divide-slate-100 border-t border-slate-100 dark:divide-slate-800 dark:border-slate-800">
          {tab === "power" ? (
            <>
              <Row
                title={tr("Von Firmware überschriebene Werte wiederherstellen", "Restore values overwritten by the firmware")}
                desc={tr(
                  "Die Framework-EC setzt Limits z. B. beim Ein-/Ausstecken des Netzteils zurück.",
                  "The Framework EC resets limits e.g. when the charger is plugged in or out.",
                )}
              >
                <Switch
                  label={tr("Automatisch wiederherstellen", "Restore automatically")}
                  checked={config.autoReapply}
                  onChange={(v) => draft.set({ ...config, autoReapply: v })}
                />
              </Row>
              <Row
                title={tr("Nach dem Systemstart anwenden", "Apply after system start")}
                desc={tr(
                  "Sonst gelten nach einem Neustart die Firmware-Werte; Windows-Energieplanwerte werden dann zurückgesetzt.",
                  "Otherwise the firmware values apply after a restart; Windows power plan values are reset then.",
                )}
              >
                <Switch
                  label={tr("Nach dem Systemstart anwenden", "Apply after system start")}
                  checked={config.applyOnBoot}
                  onChange={(v) => draft.set({ ...config, applyOnBoot: v })}
                />
              </Row>
            </>
          ) : (
            <Row
              title={tr("Curve Optimizer nach dem Systemstart anwenden", "Apply the Curve Optimizer after system start")}
              desc={tr(
                "Erst einschalten, wenn der Wert über Tage stabil lief. Nach einem Absturz im Test wird er nie automatisch gesetzt.",
                "Only switch on once the value ran stable for days. After a crash during the test it is never set automatically.",
              )}
            >
              <Switch
                label={tr("Curve Optimizer nach dem Systemstart anwenden", "Apply the Curve Optimizer after system start")}
                checked={config.coOnBoot}
                onChange={(v) => draft.set({ ...config, coOnBoot: v })}
              />
            </Row>
          )}
        </div>
      </Card>
    </>
  );
}

function PowerModeCard({ current, energySaver, run }: { current: PowerMode | null; energySaver: boolean; run: Run }) {
  return (
    <Card title={tr("Windows-Energiemodus", "Windows power mode")}>
      <p className="mb-3 text-sm text-slate-500">
        {tr(
          "Wirkt ohne Hilfsdienst. Framework ordnet jedem Modus eigene Firmware-Powerlimits zu; eigene Limits unten überschreiben sie.",
          "Works without the helper service. Framework maps each mode to its own firmware power limits; your own limits below override them.",
        )}
      </p>
      {energySaver && (
        <div className="mb-3">
          <Notice tone="warn">
            {tr(
              "Windows-Energiesparen ist eingeschaltet und hält den Modus auf „Beste Energieeffizienz“. Zum Umschalten unter Einstellungen > System > Energie ausschalten.",
              "Windows energy saver is on and keeps the mode at “Best power efficiency”. Turn it off under Settings > System > Power to switch.",
            )}
          </Notice>
        </div>
      )}
      <div
        className="grid grid-cols-1 gap-2 sm:grid-cols-3"
        role="radiogroup"
        aria-label={tr("Windows-Energiemodus", "Windows power mode")}
      >
        {powerModes().map((m) => (
          <button
            key={m.id}
            role="radio"
            aria-checked={current === m.id}
            disabled={energySaver && m.id !== "efficiency"}
            onClick={() => run(() => setPowerMode(m.id), `${tr("Energiemodus", "Power mode")}: ${m.label}`)}
            className={`rounded-lg border px-3 py-2 text-left text-sm transition ${
              current === m.id ? "border-accent bg-accent/10" : "border-slate-300 hover:border-accent dark:border-slate-600"
            } disabled:cursor-not-allowed disabled:opacity-40`}
          >
            <div className="font-medium">
              {current === m.id && "✓ "}
              {m.label}
            </div>
            <div className="text-xs text-slate-500">{m.desc}</div>
          </button>
        ))}
      </div>
    </Card>
  );
}

function SlotPicker({
  active,
  value,
  onChange,
}: {
  active: ProfileSlot;
  value: ProfileSlot;
  onChange: (s: ProfileSlot) => void;
}) {
  return (
    <div className="mb-4 flex flex-wrap items-center gap-3">
      <span className="text-sm text-slate-500">{tr("Profil bearbeiten:", "Edit profile:")}</span>
      <div className="flex rounded-lg bg-slate-100 p-0.5 dark:bg-slate-800" role="radiogroup" aria-label={tr("Profil", "Profile")}>
        {(["ac", "dc", "saver"] as ProfileSlot[]).map((s) => (
          <button
            key={s}
            role="radio"
            aria-checked={value === s}
            onClick={() => onChange(s)}
            className={`rounded-md px-3 py-1 text-sm transition ${
              value === s ? "bg-white font-medium shadow-sm dark:bg-slate-600" : "text-slate-500 hover:text-slate-900 dark:hover:text-slate-100"
            }`}
          >
            {slotLabel[s]}
            {active === s && (
              <span className="ml-1.5 text-xs text-emerald-600 dark:text-emerald-400">● {tr("aktiv", "active")}</span>
            )}
          </button>
        ))}
      </div>
    </div>
  );
}

function OrderHint({ profile }: { profile: TuneProfile }) {
  const { stapmW, slowW, fastW } = profile;
  const bad =
    (stapmW !== null && slowW !== null && slowW < stapmW) ||
    (slowW !== null && fastW !== null && fastW < slowW) ||
    (stapmW !== null && fastW !== null && fastW < stapmW);
  if (!bad) return null;
  return (
    <p className="mt-2 text-sm text-orange-700 dark:text-orange-400">
      ⚠{" "}
      {tr(
        "Üblich ist Dauerleistung ≤ Boost (Slow) ≤ Kurzboost (Fast). Sonst greift das kleinere Limit.",
        "Usual is sustained ≤ boost (slow) ≤ short boost (fast). Otherwise the smaller limit applies.",
      )}
    </p>
  );
}

function VoltageNotice({ view }: { view: TunerView }) {
  const trial = view.state.coTrial;
  return (
    <div className="mb-4 space-y-2">
      <Notice tone="warn">
        {tr(
          "Ryzen-CPUs haben keinen festen Spannungsoffset; der Curve Optimizer verschiebt die Spannungs-Frequenz-Kurve. In kleinen Schritten (−5) testen. Zu viel führt zu Abstürzen – ein Neustart setzt den Wert immer zurück. Die Hardware meldet den Wert nicht zurück; die Wirkung siehst du an Spannung/Temperatur bei gleichem Takt.",
          "Ryzen CPUs have no fixed voltage offset; the Curve Optimizer shifts the voltage/frequency curve. Test in small steps (−5). Too much causes crashes – a restart always resets the value. The hardware does not report the value back; you see the effect in voltage/temperature at the same clock.",
        )}
      </Notice>
      {trial.kind === "running" && (
        <Notice tone="info">
          {tr(
            `Testlauf: Der neue Wert gilt nach ${trial.seconds} s ohne Absturz als stabil.`,
            `Test run: the new value counts as stable after ${trial.seconds} s without a crash.`,
          )}
        </Notice>
      )}
      {trial.kind === "crashedLastTime" && (
        <Notice tone="error">
          ✕{" "}
          {tr(
            "Das System ist während des letzten Tests neu gestartet. Der Wert wurde nicht automatisch angewendet – bitte einen schwächeren Wert wählen.",
            "The system restarted during the last test. The value was not applied automatically – please choose a weaker value.",
          )}
        </Notice>
      )}
    </div>
  );
}
