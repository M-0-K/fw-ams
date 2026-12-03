import type { CardKind } from "./bindings/CardKind";
import type { ChargeState } from "./bindings/ChargeState";
import type { Model } from "./bindings/Model";
import type { ParamId } from "./bindings/ParamId";
import type { ParamStatus } from "./bindings/ParamStatus";
import { locale, localized, tr } from "./i18n";

const formatters = new Map<string, Intl.NumberFormat>();
const fmt = (digits: number) => {
  const key = `${locale()}/${digits}`;
  let f = formatters.get(key);
  if (!f) {
    f = new Intl.NumberFormat(locale(), { minimumFractionDigits: digits, maximumFractionDigits: digits });
    formatters.set(key, f);
  }
  return f;
};

/** Placeholder for a missing value ("n/v" / "n/a") */
export const na = () => tr("n/v", "n/a");

export function num(v: number | null | undefined, digits = 1, unit = ""): string {
  if (v === null || v === undefined || Number.isNaN(v)) return na();
  return `${fmt(digits).format(v)}${unit ? ` ${unit}` : ""}`;
}

/** Time of day in the UI language */
export const time = (ms: number) => new Date(ms).toLocaleTimeString(locale());

export function signed(v: number | null | undefined, digits = 1, unit = ""): string {
  if (v === null || v === undefined) return na();
  const s = num(v, digits, unit);
  return v > 0 ? `+${s}` : s;
}

export function duration(minutes: number | null): string {
  if (minutes === null) return na();
  const h = Math.floor(minutes / 60);
  const m = minutes % 60;
  return h > 0 ? `${h} h ${m.toString().padStart(2, "0")} min` : `${m} min`;
}

export const chargeStateLabel: Record<ChargeState, string> = localized(() => ({
  charging: tr("Lädt", "Charging"),
  discharging: tr("Entlädt", "Discharging"),
  idle: tr("Am Netz", "On AC"),
  unknown: tr("Unbekannt", "Unknown"),
}));

export const modelLabel: Record<Model, string> = localized(() => ({
  laptop12: "Framework Laptop 12",
  laptop13Intel: "Framework Laptop 13 (Intel)",
  laptop13CoreUltra: "Framework Laptop 13 (Intel Core Ultra)",
  laptop13Amd7040: "Framework Laptop 13 (AMD Ryzen 7040)",
  laptop13AmdAi300: "Framework Laptop 13 (AMD Ryzen AI 300)",
  laptop16Amd7040: "Framework Laptop 16 (AMD Ryzen 7040)",
  laptop16AmdAi300: "Framework Laptop 16 (AMD Ryzen AI 300)",
  desktop: "Framework Desktop",
  unknown: tr("Unbekanntes Gerät", "Unknown device"),
}));

/** Short label and color per card type for the slot diagram */
export const cardStyle: Record<CardKind, { short: string; color: string }> = localized(() => ({
  emptyOrPassive: { short: tr("leer", "empty"), color: "bg-slate-300 dark:bg-slate-700 text-slate-600 dark:text-slate-300" },
  usbC: { short: "USB-C", color: "bg-sky-500 text-white" },
  usbA: { short: "USB-A", color: "bg-indigo-500 text-white" },
  hdmi: { short: "HDMI", color: "bg-orange-500 text-white" },
  displayPort: { short: "DP", color: "bg-amber-500 text-white" },
  audio: { short: "Audio", color: "bg-pink-500 text-white" },
  sd: { short: "SD", color: "bg-emerald-500 text-white" },
  microSd: { short: "µSD", color: "bg-emerald-600 text-white" },
  storage: { short: "SSD", color: "bg-teal-600 text-white" },
  ethernet: { short: "LAN", color: "bg-violet-500 text-white" },
  unknown: { short: "?", color: "bg-slate-500 text-white" },
}));

export function tempColor(c: number | null): string {
  if (c === null) return "bg-slate-400";
  if (c >= 90) return "bg-red-500";
  if (c >= 75) return "bg-orange-500";
  if (c >= 60) return "bg-amber-400";
  return "bg-emerald-500";
}

// --- Advanced / tuner ---------------------------------------------------------------------------


export const paramMeta: Record<ParamId, { label: string; unit: string; digits: number; desc: string }> = localized(() => ({
  stapmW: {
    label: tr("Dauerleistung (STAPM)", "Sustained power (STAPM)"),
    unit: "W",
    digits: 1,
    desc: tr(
      "Leistung, die die APU im Mittel über Minuten halten darf. Bestimmt Lautstärke und Akkulaufzeit.",
      "Power the APU may hold on average over minutes. Decides fan noise and battery life.",
    ),
  },
  fastW: {
    label: tr("Kurzboost (PPT Fast)", "Short boost (PPT Fast)"),
    unit: "W",
    digits: 1,
    desc: tr(
      "Spitzenleistung für wenige Sekunden, z. B. beim Öffnen von Programmen.",
      "Peak power for a few seconds, e.g. when opening programs.",
    ),
  },
  slowW: {
    label: "Boost (PPT Slow)",
    unit: "W",
    digits: 1,
    desc: tr("Leistung über einige zehn Sekunden, bevor STAPM greift.", "Power over some tens of seconds before STAPM applies."),
  },
  tctlC: {
    label: tr("Temperaturgrenze (Tctl)", "Temperature limit (Tctl)"),
    unit: "°C",
    digits: 0,
    desc: tr(
      "Ab dieser CPU-Temperatur drosselt die APU. Niedriger = kühler und leiser, aber langsamer.",
      "The APU throttles from this CPU temperature on. Lower = cooler and quieter, but slower.",
    ),
  },
  coAll: {
    label: tr("Curve Optimizer (alle Kerne)", "Curve Optimizer (all cores)"),
    unit: "",
    digits: 0,
    desc: tr(
      "Negativ = weniger Spannung bei gleichem Takt (Undervolting). Zu viel führt zu Abstürzen.",
      "Negative = less voltage at the same clock (undervolting). Too much causes crashes.",
    ),
  },
  maxFreqMhz: {
    label: tr("Max. CPU-Takt", "Max. CPU clock"),
    unit: "MHz",
    digits: 0,
    desc: tr("Windows-Energieplan. 0 = unbegrenzt.", "Windows power plan. 0 = unlimited."),
  },
  boost: {
    label: tr("Boost-Modus", "Boost mode"),
    unit: "",
    digits: 0,
    desc: tr(
      "Windows-Energieplan: 0 = aus, 1 = an, 2 = aggressiv, 3 = effizient, 4 = effizient aggressiv.",
      "Windows power plan: 0 = off, 1 = on, 2 = aggressive, 3 = efficient, 4 = efficient aggressive.",
    ),
  },
  epp: {
    label: tr("Energie-Präferenz (EPP)", "Energy preference (EPP)"),
    unit: "%",
    digits: 0,
    desc: tr(
      "Windows-Energieplan: 0 = maximale Leistung, 100 = maximale Effizienz.",
      "Windows power plan: 0 = maximum performance, 100 = maximum efficiency.",
    ),
  },
}));

export const boostLabels: string[] = localized(() =>
  tr(
    [
      "Aus",
      "An",
      "Aggressiv",
      "Effizient an",
      "Effizient aggressiv",
      "Aggressiv (garantiert)",
      "Effizient aggressiv (garantiert)",
    ],
    [
      "Off",
      "On",
      "Aggressive",
      "Efficient on",
      "Efficient aggressive",
      "Aggressive (guaranteed)",
      "Efficient aggressive (guaranteed)",
    ],
  ),
);

export function paramValue(id: ParamId, v: number | null | undefined): string {
  if (v === null || v === undefined) return na();
  if (id === "boost") return boostLabels[Math.round(v)] ?? num(v, 0);
  if (id === "maxFreqMhz" && v === 0) return tr("unbegrenzt", "unlimited");
  if (id === "coAll") return signed(v, 0);
  const m = paramMeta[id];
  return num(v, m.digits, m.unit);
}

/** Badge per status: label, colors (with dark variant) and a symbol so it never relies on color alone */
export const statusStyle: Record<ParamStatus, { label: string; icon: string; color: string }> = localized(() => ({
  default: { label: tr("Standard", "default"), icon: "○", color: "bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-300" },
  pending: { label: tr("ausstehend", "pending"), icon: "…", color: "bg-amber-100 text-amber-800 dark:bg-amber-950 dark:text-amber-300" },
  applied: { label: tr("übernommen", "applied"), icon: "✓", color: "bg-emerald-100 text-emerald-800 dark:bg-emerald-950 dark:text-emerald-300" },
  unverified: { label: tr("gesendet, nicht rücklesbar", "sent, not readable"), icon: "↗", color: "bg-sky-100 text-sky-800 dark:bg-sky-950 dark:text-sky-300" },
  limited: { label: tr("begrenzt", "limited"), icon: "⊘", color: "bg-orange-100 text-orange-800 dark:bg-orange-950 dark:text-orange-300" },
  overridden: { label: tr("überschrieben", "overridden"), icon: "↺", color: "bg-orange-100 text-orange-800 dark:bg-orange-950 dark:text-orange-300" },
  rejected: { label: tr("abgelehnt", "rejected"), icon: "✕", color: "bg-red-100 text-red-800 dark:bg-red-950 dark:text-red-300" },
  unsupported: { label: tr("nicht verfügbar", "not available"), icon: "–", color: "bg-slate-100 text-slate-400 dark:bg-slate-800 dark:text-slate-500" },
}));
