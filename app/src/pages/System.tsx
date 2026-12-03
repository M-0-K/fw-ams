import type { Snapshot } from "../bindings/Snapshot";
import { modelLabel, na } from "../format";
import { tr } from "../i18n";

export default function SystemPage({ s }: { s: Snapshot }) {
  const rows: [string, string][] = [
    ["fw-ams", s.system.appVersion],
    [tr("Betriebssystem", "Operating system"), s.system.os ?? na()],
    [tr("Modell", "Model"), modelLabel[s.system.model]],
    [tr("Produkt (SMBIOS)", "Product (SMBIOS)"), s.system.product ?? na()],
    ["BIOS", s.system.biosVersion ?? na()],
    [tr("EC-Firmware", "EC firmware"), s.system.ecVersion ?? na()],
    [tr("PD-Controller", "PD controller"), s.system.pdVersions.length ? s.system.pdVersions.join(" / ") : na()],
    [tr("Framework-Gerät", "Framework device"), s.access.isFramework ? tr("ja", "yes") : tr("nein", "no")],
    [
      tr("EC-Zugriff", "EC access"),
      s.access.ec === "ok"
        ? tr("verbunden", "connected")
        : s.access.ec === "mock"
          ? tr("Mock-Daten", "mock data")
          : tr("nicht verfügbar", "not available"),
    ],
    [tr("Akku-Datenquelle", "Battery data source"), s.battery?.source ?? na()],
    [tr("Thermik-Datenquelle", "Thermal data source"), s.thermal?.source ?? na()],
  ];
  return (
    <div className="space-y-4">
      <section className="card">
        <h2 className="mb-4 font-semibold">System</h2>
        <table className="w-full text-sm">
          <tbody>
            {rows.map(([k, v]) => (
              <tr key={k} className="border-b border-slate-100 last:border-0 dark:border-slate-800">
                <td className="py-2 text-slate-500">{k}</td>
                <td className="py-2 font-medium select-text">{v}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>
      {s.access.hint && (
        <section className="card">
          <h2 className="mb-2 font-semibold">{tr("Hinweis", "Note")}</h2>
          <p className="text-sm">{s.access.hint}</p>
        </section>
      )}
    </div>
  );
}
