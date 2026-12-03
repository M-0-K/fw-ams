import type { ReactNode } from "react";
import { openPawnioSite, tunerInstall, tunerUninstall } from "../../api";
import type { TunerView } from "../../bindings/TunerView";
import { Button, ConfirmButton, Notice } from "../../components/ui";
import type { Run } from "./shared";
import { tr } from "../../i18n";

function Step({ done, children }: { done: boolean; children: ReactNode }) {
  return (
    <li className="flex gap-2">
      <span className={done ? "text-emerald-600 dark:text-emerald-400" : "text-slate-400"} aria-hidden>
        {done ? "✓" : "○"}
      </span>
      <span>{children}</span>
    </li>
  );
}

/** Service state: one green line when ready, otherwise the steps to set it up */
export default function Setup({ view, busy, run }: { view: TunerView; busy: boolean; run: Run }) {
  const st = view.state;
  const setup = view.setup;
  if (st.availability === "ready" || st.availability === "mock") {
    return (
      <Notice tone="ok" className="flex flex-wrap items-center justify-between gap-2 py-2">
        <span>
          ✓{" "}
          {st.availability === "mock"
            ? tr("Simulierte Hardware (--mock)", "Simulated hardware (--mock)")
            : tr(
                `Hilfsdienst ${st.serviceVersion ?? ""} aktiv, SMU-Zugriff über PawnIO`,
                `Helper service ${st.serviceVersion ?? ""} active, SMU access through PawnIO`,
              )}
        </span>
        {st.availability === "ready" && (
          <ConfirmButton
            disabled={busy}
            question={tr(
              "Dienst entfernen? Der Windows-Energieplan wird wiederhergestellt, Powerlimits gelten bis zum Neustart.",
              "Remove the service? The Windows power plan is restored, power limits stay until the next restart.",
            )}
            confirmLabel={tr("Entfernen", "Remove")}
            onConfirm={() => run(() => tunerUninstall(), tr("Hilfsdienst entfernt", "Helper service removed"))}
          >
            {tr("Dienst entfernen", "Remove service")}
          </ConfirmButton>
        )}
      </Notice>
    );
  }
  return (
    <Notice tone="warn" className="p-4">
      <div className="mb-2 font-semibold">{tr("Erweiterte CPU-Funktionen einrichten", "Set up advanced CPU features")}</div>
      <p className="mb-3">{st.message}</p>
      {setup.platformSupported && (
        <>
          <ol className="mb-3 space-y-1.5">
            <Step done={setup.pawnioInstalled}>
              {tr(
                "PawnIO-Treiber installieren (signierter Nachfolger von WinRing0).",
                "Install the PawnIO driver (signed successor of WinRing0).",
              )}{" "}
              {!setup.pawnioInstalled && (
                <button className="underline" onClick={() => run(openPawnioSite, tr("pawnio.eu geöffnet", "pawnio.eu opened"))}>
                  {tr("pawnio.eu öffnen", "Open pawnio.eu")}
                </button>
              )}
            </Step>
            <Step done={setup.moduleFound}>
              {setup.moduleFound
                ? tr("RyzenSMU-Modul gefunden", "RyzenSMU module found")
                : tr(
                    "RyzenSMU-Modul fehlt (Entwicklung: scripts/fetch-pawnio-module.ps1 ausführen)",
                    "RyzenSMU module missing (development: run scripts/fetch-pawnio-module.ps1)",
                  )}
            </Step>
            <Step done={setup.serviceRunning}>
              {tr(
                "fw-ams-Hilfsdienst installieren (eine Admin-Abfrage). Er nimmt nur geprüfte, begrenzte Werte an.",
                "Install the fw-ams helper service (one admin prompt). It only accepts checked, clamped values.",
              )}
              {!setup.serviceExeFound &&
                tr(
                  " – fw-ams-service.exe nicht gefunden (cargo build -p fw-ams-service).",
                  " – fw-ams-service.exe not found (cargo build -p fw-ams-service).",
                )}
            </Step>
          </ol>
          <div className="flex flex-wrap items-center gap-2">
            <Button
              variant="primary"
              disabled={busy || !setup.serviceExeFound}
              onClick={() => run(tunerInstall, tr("Hilfsdienst installiert", "Helper service installed"))}
            >
              {setup.serviceInstalled
                ? tr("Hilfsdienst neu installieren", "Reinstall helper service")
                : tr("Hilfsdienst installieren", "Install helper service")}
            </Button>
            <span className="text-xs">
              {tr(
                "Hinweis: Manche Anti-Cheat-Systeme in Spielen bemängeln geladene Low-Level-Treiber wie PawnIO.",
                "Note: some anti-cheat systems in games complain about loaded low-level drivers like PawnIO.",
              )}
            </span>
          </div>
        </>
      )}
      <p className="mt-3 text-xs">
        {tr(
          "Ohne Dienst funktionieren weiterhin: Windows-Energiemodus, Live-Takt und -Auslastung, Akkupflege.",
          "Without the service these still work: Windows power mode, live clock and load, battery care.",
        )}
      </p>
    </Notice>
  );
}
