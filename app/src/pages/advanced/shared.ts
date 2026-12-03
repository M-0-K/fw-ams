import type { PowerMode } from "../../bindings/PowerMode";
import type { ProfileSlot } from "../../bindings/ProfileSlot";
import { localized, tr } from "../../i18n";

/** Runs a backend action with busy state and a status message; resolves to success */
export type Run = (what: () => Promise<unknown>, ok: string) => Promise<boolean>;

export const slotLabel: Record<ProfileSlot, string> = localized(() => ({
  ac: tr("Netzteil", "AC"),
  dc: tr("Akku", "Battery"),
  saver: tr("Energiesparen", "Power saver"),
}));

export const powerModes = (): { id: PowerMode; label: string; desc: string }[] => [
  { id: "efficiency", label: tr("Beste Energieeffizienz", "Best power efficiency"), desc: "Framework: 15 W / 25 W" },
  { id: "balanced", label: tr("Ausbalanciert", "Balanced"), desc: "Framework: 25 W / 33 W" },
  { id: "performance", label: tr("Beste Leistung", "Best performance"), desc: "Framework: 30 W / 35 W" },
];

export const modeLabel = (m: PowerMode) => powerModes().find((p) => p.id === m)?.label ?? tr("Anderer", "Other");
