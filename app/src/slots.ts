import type { PdPort } from "./bindings/PdPort";
import type { Slot } from "./bindings/Slot";
import { locale, tr } from "./i18n";

export type Flow = { dir: "in" | "out"; watts: number; upTo: boolean };

/** Remembered card that is not reporting right now */
export const isSilent = (slot: Slot) => slot.card.confidence === "remembered";

/** "heute 14:32" / "today 14:32", or with date when older than today */
export function lastSeen(ms: number): string {
  const d = new Date(ms);
  const today = new Date().toDateString() === d.toDateString();
  return today
    ? `${tr("heute", "today")} ${d.toLocaleTimeString(locale(), { hour: "2-digit", minute: "2-digit" })}`
    : d.toLocaleString(locale(), { day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" });
}

/** What is attached to the slot, in plain words */
export function describe(slot: Slot, port?: PdPort): string {
  const devices = slot.devices
    .filter((d) => d.id !== slot.card.usbId)
    .map((d) => d.product ?? d.id);
  if (isSilent(slot)) return tr("meldet sich gerade nicht", "not reporting right now");
  switch (slot.card.kind) {
    case "hdmi":
    case "displayPort":
      return port?.dpAltMode ? tr("Monitor angeschlossen", "monitor connected") : tr("kein Monitor", "no monitor");
    case "usbC":
      if (port?.partner === "source") return port.pdContract ? tr("Ladegerät (USB PD)", "charger (USB PD)") : tr("Ladegerät (5 V, ohne PD)", "charger (5 V, no PD)");
      if (port?.partner === "sink") return devices.join(", ") || (port.pdContract ? tr("Gerät mit USB PD", "device with USB PD") : tr("Gerät", "device"));
      if (port?.partner === "audioAccessory") return tr("Audio-Adapter", "audio adapter");
      return devices.join(", ") || tr("Zubehör", "accessory");
    case "usbA":
      return devices.join(", ") || tr("kein Gerät erkannt", "no device detected");
    case "emptyOrPassive":
      return tr("nichts angeschlossen", "nothing connected");
    case "unknown":
      return devices.join(", ") || slot.card.name;
    default:
      return devices.join(", ") || tr("bereit", "ready");
  }
}

/** Power flowing through a PD port, from the laptop's point of view */
export function flow(port?: PdPort): Flow | null {
  if (!port || port.powerW <= 0) return null;
  if (port.powerRole === "sink") return { dir: "in", watts: port.powerW, upTo: false };
  if (port.powerRole === "source") return { dir: "out", watts: port.powerW, upTo: !port.pdContract };
  return null;
}

export type SlotRow = { position: "back" | "middle" | "front"; left?: Slot; right?: Slot };

const POSITIONS = ["back", "middle", "front"] as const;

/** Slots grouped into rows from back to front, as they sit in the chassis (2x2, 2x3, 1x2 ...) */
export function slotRows(slots: Slot[]): SlotRow[] {
  return POSITIONS.map((position) => ({
    position,
    left: slots.find((s) => s.location.side === "left" && s.location.position === position),
    right: slots.find((s) => s.location.side === "right" && s.location.position === position),
  })).filter((r) => r.left || r.right);
}
