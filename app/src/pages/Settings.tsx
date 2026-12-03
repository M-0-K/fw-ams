import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState, type ReactNode } from "react";
import { NumberInput, Row, Switch } from "../components/controls";
import ResetPanel from "../components/ResetPanel";
import { Button, ConfirmButton, Toast, useFlash } from "../components/ui";
import type { AlertSettings } from "../bindings/AlertSettings";
import type { BatterySettings } from "../bindings/BatterySettings";
import type { LanguageSetting } from "../bindings/LanguageSetting";
import type { Settings } from "../bindings/Settings";
import type { Theme } from "../bindings/Theme";
import { forgetCards, setSettings, useSettings } from "../api";
import { tr } from "../i18n";

const themes = (): { id: Theme; label: string }[] => [
  { id: "system", label: "System" },
  { id: "light", label: tr("Hell", "Light") },
  { id: "dark", label: tr("Dunkel", "Dark") },
];

/** Language names stay in their own language, so they can be found in either */
const languages = (): { id: LanguageSetting; label: string }[] => [
  { id: "system", label: "System" },
  { id: "de", label: "Deutsch" },
  { id: "en", label: "English" },
];

function Section({ title, actions, children }: { title: string; actions?: ReactNode; children: ReactNode }) {
  return (
    <section className="card divide-y divide-slate-100 dark:divide-slate-800">
      <div className="flex flex-wrap items-center justify-between gap-2 pb-2">
        <h2 className="font-semibold">{title}</h2>
        {actions}
      </div>
      {children}
    </section>
  );
}

function Segmented<T extends string>({
  label,
  options,
  value,
  onChange,
}: {
  label: string;
  options: { id: T; label: string }[];
  value: T;
  onChange: (v: T) => void;
}) {
  return (
    <div className="flex rounded-lg bg-slate-100 p-0.5 dark:bg-slate-800" role="radiogroup" aria-label={label}>
      {options.map((o) => (
        <button
          key={o.id}
          role="radio"
          aria-checked={value === o.id}
          onClick={() => onChange(o.id)}
          className={`rounded-md px-3 py-1 text-sm transition ${
            value === o.id
              ? "bg-white font-medium shadow-sm dark:bg-slate-600"
              : "text-slate-500 hover:text-slate-900 dark:hover:text-slate-100"
          }`}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}

export default function SettingsPage() {
  const live = useSettings();
  const [settings, setLocal] = useState<Settings | null>(null);
  const [msg, flash] = useFlash();
  const [panel, setPanel] = useState<"disable" | "factory" | null>(null);

  // Follow the backend, e.g. after a reset or a change on the Advanced page
  useEffect(() => {
    if (live) setLocal(live);
  }, [live]);

  if (!settings) return <div className="card text-slate-400">{tr("Lade Einstellungen…", "Loading settings…")}</div>;

  // Every change is saved right away
  const update = (patch: Partial<Settings>) => {
    const next = { ...settings, ...patch };
    setLocal(next);
    setSettings(next)
      // Read when shown: after switching the language the message is already in the new one
      .then(() => flash(() => tr("Gespeichert ✓", "Saved ✓")))
      .catch((e) => flash(tr(`Fehler beim Speichern: ${e}`, `Saving failed: ${e}`), true));
  };
  const a = settings.alerts;
  const alerts = (patch: Partial<AlertSettings>) => update({ alerts: { ...a, ...patch } });
  const b = settings.battery;
  const battery = (patch: Partial<BatterySettings>) => update({ battery: { ...b, ...patch } });

  const testNotification = () =>
    invoke("test_notification")
      .then(() => flash(tr("Test-Benachrichtigung gesendet", "Test notification sent")))
      .catch((e) => flash(tr(`Benachrichtigung fehlgeschlagen: ${e}`, `Notification failed: ${e}`), true));

  return (
    <div className="max-w-2xl space-y-4">
      <Section title={tr("Darstellung", "Appearance")}>
        <Row title={tr("Sprache", "Language")} desc={tr("System folgt der Sprache des Betriebssystems.", "System follows the operating system language.")}>
          <Segmented
            label={tr("Sprache", "Language")}
            options={languages()}
            value={settings.language}
            onChange={(language) => update({ language })}
          />
        </Row>
        <Row
          title={tr("Farbschema", "Color scheme")}
          desc={tr("System folgt der Windows- bzw. Linux-Einstellung.", "System follows the Windows or Linux setting.")}
        >
          <Segmented
            label={tr("Farbschema", "Color scheme")}
            options={themes()}
            value={settings.theme}
            onChange={(theme) => update({ theme })}
          />
        </Row>
      </Section>

      <Section title={tr("Allgemein", "General")}>
        <Row title={tr("Mit dem System starten", "Start with the system")} desc={tr("fw-ams startet bei der Anmeldung.", "fw-ams starts when you log in.")}>
          <Switch
            label={tr("Mit dem System starten", "Start with the system")}
            checked={settings.autostart}
            onChange={(v) => update({ autostart: v })}
          />
        </Row>
        <Row
          title={tr("Beim Autostart nur im Tray starten", "Start in the tray on autostart")}
          desc={tr("Das Fenster bleibt zu, nur das Tray-Symbol erscheint.", "The window stays closed, only the tray icon appears.")}
        >
          <Switch
            label={tr("Beim Autostart nur im Tray starten", "Start in the tray on autostart")}
            checked={settings.startMinimized}
            disabled={!settings.autostart}
            onChange={(v) => update({ startMinimized: v })}
          />
        </Row>
        <Row
          title={tr("Aktualisierung", "Refresh")}
          desc={tr("Wie oft die Hardware abgefragt wird (0,5 bis 60 s).", "How often the hardware is read (0.5 to 60 s).")}
        >
          <NumberInput
            value={settings.pollIntervalMs / 1000}
            min={0.5}
            max={60}
            unit="s"
            onCommit={(v) => update({ pollIntervalMs: Math.round(v * 1000) })}
          />
        </Row>
      </Section>

      <Section title={tr("Erweiterte Funktionen", "Advanced features")}>
        <Row
          title={tr("CPU-Tuning, Akkupflege und Sparmodus", "CPU tuning, battery care and power saver")}
          desc={
            settings.advancedFeatures
              ? tr(
                  "Funktionen, die das System verändern: Powerlimits, Ladelimit, Ladestrom, Energiemodus. Ausschalten stellt alles auf den Stand vor fw-ams zurück.",
                  "Features that change the system: power limits, charge limit, charge current, power mode. Switching off restores everything to how it was before fw-ams.",
                )
              : tr("Aus: fw-ams überwacht nur und verändert nichts am System.", "Off: fw-ams only monitors and changes nothing on the system.")
          }
        >
          <Switch
            label={tr("Erweiterte Funktionen", "Advanced features")}
            checked={settings.advancedFeatures}
            disabled={panel !== null}
            onChange={(v) => (v ? update({ advancedFeatures: true }) : setPanel("disable"))}
          />
        </Row>
        {panel === "disable" && <ResetPanel factory={false} onClose={() => setPanel(null)} />}
      </Section>

      {settings.advancedFeatures && (
        <Section title={tr("Energiesparen bei niedrigem Akku", "Power saving on low battery")}>
          <Row
            title={tr("Automatischer Sparmodus", "Automatic power saver")}
            desc={tr(
              "Im Akkubetrieb unter dem Schwellwert sparsamer arbeiten; ab 5 % darüber oder am Netzteil wieder normal.",
              "On battery below the threshold, work more economically; back to normal 5 % above it or on AC.",
            )}
          >
            <NumberInput
              value={b.saverPercent}
              min={5}
              max={50}
              unit="%"
              disabled={!b.saver}
              onCommit={(v) => battery({ saverPercent: v })}
            />
            <Switch label={tr("Automatischer Sparmodus", "Automatic power saver")} checked={b.saver} onChange={(v) => battery({ saver: v })} />
          </Row>
          <Row
            title={tr("Windows-Energiemodus umschalten", "Switch the Windows power mode")}
            desc={tr(
              "„Beste Energieeffizienz“ (Framework: 15 W dauerhaft), danach den vorherigen Modus wiederherstellen.",
              "\"Best power efficiency\" (Framework: 15 W sustained), then restore the previous mode.",
            )}
          >
            <Switch
              label={tr("Windows-Energiemodus umschalten", "Switch the Windows power mode")}
              checked={b.saverPowerMode}
              disabled={!b.saver}
              onChange={(v) => battery({ saverPowerMode: v })}
            />
          </Row>
          <div className="py-3 text-xs text-slate-500">
            {tr(
              "Zusätzlich gilt das Sparprofil unter Erweitert → Leistung & Takt, sofern der Hilfsdienst installiert ist. Ladelimit und Ladestrom stellst du unter Erweitert → Akkupflege ein.",
              "In addition the saver profile under Advanced → Power & clock applies, if the helper service is installed. Set charge limit and charge current under Advanced → Battery care.",
            )}
          </div>
        </Section>
      )}

      <Section
        title={tr("Benachrichtigungen", "Notifications")}
        actions={<Button onClick={testNotification}>{tr("Test-Benachrichtigung senden", "Send test notification")}</Button>}
      >
        <Row title={tr("Akku fast leer", "Battery low")} desc={tr("Warnung beim Entladen unter dem Schwellwert.", "Warning when discharging below the threshold.")}>
          <NumberInput
            value={a.batteryLowPercent}
            min={2}
            max={99}
            unit="%"
            disabled={!a.batteryLow}
            onCommit={(v) => alerts({ batteryLowPercent: v })}
          />
          <Switch label={tr("Akku fast leer", "Battery low")} checked={a.batteryLow} onChange={(v) => alerts({ batteryLow: v })} />
        </Row>
        <Row
          title={tr("Akku kritisch", "Battery critical")}
          desc={tr("Zweite, dringende Warnung. Muss unter der ersten Stufe liegen.", "Second, urgent warning. Must be below the first level.")}
        >
          <NumberInput
            value={a.batteryCriticalPercent}
            min={1}
            max={a.batteryLowPercent - 1}
            unit="%"
            disabled={!a.batteryCritical}
            onCommit={(v) => alerts({ batteryCriticalPercent: v })}
          />
          <Switch
            label={tr("Akku kritisch", "Battery critical")}
            checked={a.batteryCritical}
            onChange={(v) => alerts({ batteryCritical: v })}
          />
        </Row>
        <Row
          title={tr("Ladelimit erreicht", "Charge limit reached")}
          desc={tr("Die Ladung pausiert am eingestellten Limit.", "Charging pauses at the set limit.")}
        >
          <Switch
            label={tr("Ladelimit erreicht", "Charge limit reached")}
            checked={a.chargeLimitReached}
            onChange={(v) => alerts({ chargeLimitReached: v })}
          />
        </Row>
        <Row
          title={tr("Schwaches Ladegerät", "Weak charger")}
          desc={tr("Das Netzteil liefert weniger als den Schwellwert.", "The charger delivers less than the threshold.")}
        >
          <NumberInput
            value={a.weakChargerWatts}
            min={5}
            max={240}
            unit="W"
            disabled={!a.weakCharger}
            onCommit={(v) => alerts({ weakChargerWatts: v })}
          />
          <Switch label={tr("Schwaches Ladegerät", "Weak charger")} checked={a.weakCharger} onChange={(v) => alerts({ weakCharger: v })} />
        </Row>
        <Row
          title={tr("CPU-Drosselung", "CPU throttling")}
          desc={tr("Der Embedded Controller bremst die CPU aus.", "The embedded controller slows the CPU down.")}
        >
          <Switch label={tr("CPU-Drosselung", "CPU throttling")} checked={a.throttling} onChange={(v) => alerts({ throttling: v })} />
        </Row>
        <Row title={tr("Hohe Temperatur", "High temperature")} desc={tr("Ein Sensor erreicht den Schwellwert.", "A sensor reaches the threshold.")}>
          <NumberInput
            value={a.highTempCelsius}
            min={50}
            max={110}
            unit="°C"
            disabled={!a.highTemp}
            onCommit={(v) => alerts({ highTempCelsius: v })}
          />
          <Switch label={tr("Hohe Temperatur", "High temperature")} checked={a.highTemp} onChange={(v) => alerts({ highTemp: v })} />
        </Row>
        <Row
          title={tr("Expansion Card gesteckt/entfernt", "Expansion card plugged/removed")}
          desc={tr("Meldung, sobald sich ein Slot ändert.", "Notification as soon as a slot changes.")}
        >
          <Switch
            label={tr("Expansion Card gesteckt/entfernt", "Expansion card plugged/removed")}
            checked={a.cardChanges}
            onChange={(v) => alerts({ cardChanges: v })}
          />
        </Row>
      </Section>

      <Section title="Expansion Cards">
        <Row
          title={tr("Gemerkte Karten", "Remembered cards")}
          desc={tr(
            "fw-ams merkt sich, welche Karte in welchem Slot steckt. Passive USB-A- und USB-C-Karten werden so auch angezeigt, wenn sie sich gerade nicht melden. Nach dem Umstecken hier vergessen.",
            "fw-ams remembers which card sits in which slot. Passive USB-A and USB-C cards are shown even when they are not reporting. Forget them here after moving cards around.",
          )}
        >
          <ConfirmButton
            question={tr("Alle vergessen?", "Forget all?")}
            onConfirm={() =>
              forgetCards()
                .then(() => flash(tr("Gemerkte Karten gelöscht", "Remembered cards deleted")))
                .catch((e) => flash(String(e), true))
            }
          >
            {tr("Alle vergessen", "Forget all")}
          </ConfirmButton>
        </Row>
      </Section>

      <Section title={tr("Zurücksetzen", "Reset")}>
        <Row
          title={tr("Werkseinstellungen", "Factory settings")}
          desc={tr(
            "Macht alle Änderungen von fw-ams am System rückgängig und setzt die App auf den Auslieferungszustand.",
            "Undoes all changes fw-ams made to the system and resets the app to its initial state.",
          )}
        >
          <Button variant="danger" disabled={panel !== null} onClick={() => setPanel("factory")}>
            {tr("Zurücksetzen…", "Reset…")}
          </Button>
        </Row>
        {panel === "factory" && <ResetPanel factory onClose={() => setPanel(null)} />}
      </Section>

      <Toast msg={msg} />
    </div>
  );
}
