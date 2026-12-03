import { useState } from "react";
import type { ProfileSlot } from "../bindings/ProfileSlot";
import type { Snapshot } from "../bindings/Snapshot";
import type { TunerConfig } from "../bindings/TunerConfig";
import type { TunerView } from "../bindings/TunerView";
import { setSettings, useChargeControl, useSettings, useTuner } from "../api";
import Stat from "../components/Stat";
import { Toast, useFlash } from "../components/ui";
import BatteryCare from "./advanced/BatteryCare";
import Events from "./advanced/Events";
import Live from "./advanced/Live";
import Setup from "./advanced/Setup";
import { modeLabel, slotLabel, type Run } from "./advanced/shared";
import Tuning from "./advanced/Tuning";
import { na } from "../format";
import { tr } from "../i18n";

const tabs = () =>
  [
    { id: "live", label: tr("Live-Analyse", "Live analysis") },
    { id: "power", label: tr("Leistung & Takt", "Power & clock") },
    { id: "voltage", label: tr("Spannung", "Voltage") },
    { id: "battery", label: tr("Akkupflege", "Battery care") },
    { id: "events", label: tr("Ereignisse", "Events") },
  ] as const;
type Tab = ReturnType<typeof tabs>[number]["id"];

export default function AdvancedPage({ s }: { s: Snapshot }) {
  const { view, history } = useTuner();
  const charge = useChargeControl();
  const settings = useSettings();
  const [tab, setTab] = useState<Tab>("live");
  const [draft, setDraft] = useState<TunerConfig | null>(null);
  const [slot, setSlot] = useState<ProfileSlot | null>(null);
  const [busy, setBusy] = useState(false);
  const [msg, flash] = useFlash();

  if (!view) return <div className="card text-slate-400">{tr("Verbinde mit dem Tuner…", "Connecting to the tuner…")}</div>;
  const dirty = draft !== null && JSON.stringify(draft) !== JSON.stringify(view.state.config);

  const run: Run = async (what, ok) => {
    setBusy(true);
    try {
      await what();
      flash(ok);
      return true;
    } catch (e) {
      flash(String(e), true);
      return false;
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="space-y-4">
      <Header view={view} s={s} />
      <Setup view={view} busy={busy} run={run} />

      <div className="flex flex-wrap items-center gap-1 border-b border-slate-200 dark:border-slate-800" role="tablist">
        {tabs().map((t) => (
          <button
            key={t.id}
            role="tab"
            aria-selected={tab === t.id}
            onClick={() => setTab(t.id)}
            className={`-mb-px border-b-2 px-3 py-2 text-sm font-medium transition ${
              tab === t.id
                ? "border-accent text-accent"
                : "border-transparent text-slate-500 hover:text-slate-900 dark:hover:text-slate-100"
            }`}
          >
            {t.label}
            {dirty && (t.id === "power" || t.id === "voltage") && (
              <span className="ml-1 text-amber-500" title={tr("Nicht übernommene Änderungen", "Changes not applied")}>
                ●
              </span>
            )}
          </button>
        ))}
        {busy && <span className="ml-auto text-sm text-slate-500">{tr("Bitte warten…", "Please wait…")}</span>}
      </div>

      {tab === "live" && (
        <Live
          view={view}
          history={history}
          windowMin={settings?.chartWindowMin ?? 10}
          onWindow={(chartWindowMin) =>
            settings && setSettings({ ...settings, chartWindowMin }).catch((e) => flash(String(e), true))
          }
        />
      )}
      {(tab === "power" || tab === "voltage") && (
        <Tuning
          tab={tab}
          view={view}
          draft={{ value: draft, set: setDraft, slot, setSlot }}
          busy={busy}
          run={run}
        />
      )}
      {tab === "battery" && settings && <BatteryCare charge={charge} settings={settings} s={s} run={run} />}
      {tab === "events" && <Events view={view} />}
      <Toast msg={msg} />
    </div>
  );
}

function Header({ view, s }: { view: TunerView; s: Snapshot }) {
  const st = view.state;
  const cpu = st.cpu;
  return (
    <div className="card grid grid-cols-2 gap-4 md:grid-cols-5">
      <Stat
        label="CPU"
        value={<span className="text-base">{cpu?.name ?? na()}</span>}
        sub={cpu ? `${cpu.family} · ${cpu.cores} ${tr("Kerne", "cores")} / ${cpu.threads} Threads` : undefined}
      />
      <Stat
        label="SMU"
        value={cpu?.smuVersion ?? na()}
        sub={
          cpu?.pmTableVersion != null
            ? `${tr("PM-Tabelle", "PM table")} 0x${cpu.pmTableVersion.toString(16).toUpperCase()}${
                cpu.pmTableFull ? "" : tr(" (Kernwerte unbekannt)", " (core values unknown)")
              }`
            : undefined
        }
      />
      <Stat label={tr("Energiequelle", "Power source")} value={s.charger.acPresent ? tr("Netzteil", "AC") : tr("Akku", "Battery")} />
      <Stat label={tr("Aktives Profil", "Active profile")} value={slotLabel[st.activeSlot]} />
      <Stat label={tr("Windows-Energiemodus", "Windows power mode")} value={view.powerMode ? modeLabel(view.powerMode) : na()} />
    </div>
  );
}
