import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { useSettings, useSnapshot } from "./api";
import { useTheme } from "./theme";
import { time } from "./format";
import { tr, useLang } from "./i18n";
import Overview from "./pages/Overview";
import Ports from "./pages/Ports";
import DockPage from "./pages/Dock";
import ThermalPage from "./pages/Thermal";
import SystemPage from "./pages/System";
import SettingsPage from "./pages/Settings";
import AdvancedPage from "./pages/Advanced";

const pages = () =>
  [
    { id: "overview", label: tr("Übersicht", "Overview"), icon: "◐" },
    { id: "ports", label: tr("Ports & Karten", "Ports & cards"), icon: "⇆" },
    { id: "dock", label: tr("Dockingstation", "Docking station"), icon: "▭" },
    { id: "thermal", label: tr("Thermik", "Thermals"), icon: "≋" },
    { id: "system", label: "System", icon: "ⓘ" },
    { id: "advanced", label: tr("Erweitert", "Advanced"), icon: "⚡" },
    { id: "settings", label: tr("Einstellungen", "Settings"), icon: "⚙" },
  ] as const;

type PageId = ReturnType<typeof pages>[number]["id"];

export default function App() {
  // Re-renders the whole window when the language changes
  useLang();
  const [page, setPage] = useState<PageId>("overview");
  const snapshot = useSnapshot();
  const [slot, setSlot] = useState<number>();
  const settings = useSettings();
  useTheme(settings?.theme);
  // Extra features off: the Advanced page has nothing to show
  const advanced = settings?.advancedFeatures ?? true;
  const visible = pages().filter((p) => p.id !== "advanced" || advanced);
  useEffect(() => {
    if (!advanced && page === "advanced") setPage("overview");
  }, [advanced, page]);

  const openPorts = (n?: number) => {
    setSlot(n);
    setPage("ports");
  };

  // The tray flyout asks to show one slot
  useEffect(() => {
    const unlisten = listen<number>("navigate", (e) => openPorts(e.payload));
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  return (
    <div className="flex h-screen">
      <nav className="flex w-52 shrink-0 flex-col gap-1 border-r border-slate-200 bg-white p-3 dark:border-slate-800 dark:bg-slate-900">
        <div className="mb-4 flex items-center gap-2 px-2 pt-2">
          <span className="h-3 w-3 rounded-full bg-accent" />
          <span className="text-lg font-bold">fw-ams</span>
        </div>
        {visible.map((p) => (
          <button
            key={p.id}
            onClick={() => setPage(p.id)}
            aria-current={page === p.id ? "page" : undefined}
            className={`flex items-center gap-3 rounded-lg px-3 py-2 text-left text-sm font-medium transition ${
              page === p.id
                ? "bg-accent/10 text-accent"
                : "text-slate-600 hover:bg-slate-100 dark:text-slate-300 dark:hover:bg-slate-800"
            }`}
          >
            <span className="w-4 text-center">{p.icon}</span>
            {p.label}
          </button>
        ))}
        <div className="mt-auto px-2 text-xs text-slate-400">
          {snapshot?.access.ec === "mock" && (
            <div className="mb-1 font-semibold text-amber-500">{tr("Mock-Daten", "Mock data")}</div>
          )}
          {snapshot
            ? tr(`Stand ${time(snapshot.timestampMs)}`, `As of ${time(snapshot.timestampMs)}`)
            : tr("Warte auf Daten…", "Waiting for data…")}
        </div>
      </nav>

      <main className="flex-1 overflow-y-auto p-6">
        {!snapshot ? (
          <div className="flex h-full items-center justify-center text-slate-400">
            {tr("Lese Hardware…", "Reading hardware…")}
          </div>
        ) : (
          <>
            {snapshot.access.hint && snapshot.access.ec !== "mock" && (
              <div className="mb-4 rounded-xl border border-amber-300 bg-amber-50 p-4 text-sm text-amber-900 dark:border-amber-700 dark:bg-amber-950 dark:text-amber-200">
                {snapshot.access.hint}
              </div>
            )}
            {page === "overview" && <Overview s={snapshot} onOpenPorts={openPorts} />}
            {page === "ports" && <Ports s={snapshot} initialSlot={slot} advanced={advanced} />}
            {page === "dock" && <DockPage />}
            {page === "thermal" && <ThermalPage s={snapshot} />}
            {page === "system" && <SystemPage s={snapshot} />}
            {page === "advanced" && advanced && <AdvancedPage s={snapshot} />}
          </>
        )}
        {page === "settings" && <SettingsPage />}
      </main>
    </div>
  );
}
