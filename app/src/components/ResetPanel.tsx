import { useEffect, useState } from "react";
import { getSetup, resetSystem } from "../api";
import type { ResetReport } from "../bindings/ResetReport";
import type { SetupInfo } from "../bindings/SetupInfo";
import type { StepResult } from "../bindings/StepResult";
import { Button, Notice } from "./ui";
import { localized, tr } from "../i18n";

const resultStyle: Record<StepResult, { icon: string; label: string; color: string }> = localized(() => ({
  done: { icon: "✓", label: tr("erledigt", "done"), color: "text-emerald-600 dark:text-emerald-400" },
  skipped: { icon: "–", label: tr("nichts zu tun", "nothing to do"), color: "text-slate-400" },
  failed: { icon: "✕", label: tr("fehlgeschlagen", "failed"), color: "text-red-600 dark:text-red-400" },
}));

/**
 * Explains what a reset undoes, asks whether to remove the helper service, runs it and shows
 * the report step by step. `factory` = all settings to defaults, otherwise only the extra
 * features are switched off.
 */
export default function ResetPanel({ factory, onClose }: { factory: boolean; onClose: () => void }) {
  const [setup, setSetup] = useState<SetupInfo | null>(null);
  const [removeService, setRemoveService] = useState(true);
  const [busy, setBusy] = useState(false);
  const [report, setReport] = useState<ResetReport | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    getSetup().then(setSetup).catch(() => {});
  }, []);

  const serviceInstalled = setup?.serviceInstalled ?? false;
  const start = () => {
    setBusy(true);
    setError(null);
    resetSystem({ factory, removeService: removeService && serviceInstalled })
      .then(setReport)
      .catch((e) => setError(String(e)))
      .finally(() => setBusy(false));
  };

  if (report) {
    const failed = report.steps.some((s) => s.result === "failed");
    return (
      <div className="space-y-3 py-3" role="status">
        <Notice tone={failed ? "warn" : "ok"}>
          {failed
            ? tr("Zurückgesetzt, aber nicht alles hat geklappt – Details unten.", "Reset, but not everything worked – details below.")
            : factory
              ? tr(
                  "fw-ams ist auf Werkseinstellungen zurückgesetzt. Das System läuft wieder mit den Werten von vorher.",
                  "fw-ams is reset to factory settings. The system runs with its previous values again.",
                )
              : tr(
                  "Erweiterte Funktionen sind aus. Das System läuft wieder mit den Werten von vorher.",
                  "Advanced features are off. The system runs with its previous values again.",
                )}
        </Notice>
        <ul className="space-y-1.5 text-sm">
          {report.steps.map((s) => {
            const r = resultStyle[s.result];
            return (
              <li key={s.label} className="flex gap-2">
                <span className={`w-4 shrink-0 text-center ${r.color}`} aria-label={r.label}>
                  {r.icon}
                </span>
                <span>
                  <span className="font-medium">{s.label}</span>
                  {s.detail && <span className="text-slate-500"> – {s.detail}</span>}
                </span>
              </li>
            );
          })}
        </ul>
        <Button onClick={onClose}>{tr("Schließen", "Close")}</Button>
      </div>
    );
  }

  return (
    <div className="space-y-3 py-3">
      <div className="text-sm">
        <div className="mb-1 font-medium">{tr("Das wird rückgängig gemacht:", "This is undone:")}</div>
        <ul className="list-inside list-disc space-y-0.5 text-slate-600 dark:text-slate-300">
          <li>
            {tr(
              "CPU-Tuning: Profile leeren, Powerlimits, Curve Optimizer und Windows-Energieplan auf Standard",
              "CPU tuning: clear profiles, power limits, Curve Optimizer and Windows power plan back to default",
            )}
          </li>
          <li>
            {tr(
              "Ladelimit: ursprünglicher Wert zurück in den Embedded Controller, Ladestrom ohne Limit",
              "Charge limit: original value back into the embedded controller, charge current unlimited",
            )}
          </li>
          <li>
            {tr(
              "Energiesparmodus beenden, vorherigen Windows-Energiemodus wiederherstellen",
              "End power saver, restore the previous Windows power mode",
            )}
          </li>
          {factory ? (
            <>
              <li>{tr("Alle Einstellungen auf Standard, Autostart-Eintrag entfernen", "All settings to default, remove autostart entry")}</li>
              <li>{tr("Gemerkte Expansion Cards löschen", "Delete remembered expansion cards")}</li>
            </>
          ) : (
            <li className="list-none pt-1 text-slate-500">
              {tr(
                "Die Überwachung (Akku, Ports, Thermik, Benachrichtigungen) läuft weiter. Einschalten geht jederzeit wieder.",
                "Monitoring (battery, ports, thermals, notifications) keeps running. You can switch it on again any time.",
              )}
            </li>
          )}
        </ul>
      </div>
      {serviceInstalled && (
        <label className="flex items-start gap-2 text-sm">
          <input
            type="checkbox"
            className="mt-0.5 accent-accent"
            checked={removeService}
            onChange={(e) => setRemoveService(e.target.checked)}
          />
          <span>
            {tr(
              "Hilfsdienst deinstallieren und seine Profile löschen (eine Admin-Abfrage)",
              "Uninstall the helper service and delete its profiles (one admin prompt)",
            )}
            <span className="block text-xs text-slate-500">
              {tr(
                "Ohne Deinstallation bleibt der Dienst mit leeren Profilen installiert.",
                "Without uninstalling, the service stays installed with empty profiles.",
              )}
            </span>
          </span>
        </label>
      )}
      <p className="text-xs text-slate-500">
        {tr(
          "Powerlimits und Curve Optimizer liegen nur im Arbeitsspeicher der CPU – spätestens ein Neustart setzt sie sicher zurück.",
          "Power limits and the Curve Optimizer only live in the CPU's memory – a restart resets them for sure.",
        )}
      </p>
      {error && <Notice tone="error">{error}</Notice>}
      <div className="flex flex-wrap gap-2">
        <Button variant="danger" onClick={start} disabled={busy}>
          {busy
            ? tr("Bitte warten…", "Please wait…")
            : factory
              ? tr("Auf Werkseinstellungen zurücksetzen", "Reset to factory settings")
              : tr("Ausschalten und zurücksetzen", "Switch off and reset")}
        </Button>
        <Button onClick={onClose} disabled={busy}>
          {tr("Abbrechen", "Cancel")}
        </Button>
      </div>
    </div>
  );
}
