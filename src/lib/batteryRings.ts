import type { DeviceBattery, SystemStatus } from "./api";

/** Rings in the widget; unused ones are drawn empty, like the iOS batteries widget. */
export const SLOTS = 4;

export type RingKind = "laptop" | DeviceBattery["kind"];

export interface Ring {
  kind: RingKind;
  name: string;
  percent: number;
  charging: boolean;
}

/**
 * The widget's rings: the computer's own battery first (laptops only — desktops have none), then the connected
 * Bluetooth devices that report theirs, padded with empty slots (null). Null when there is nothing to show,
 * so a desktop PC without such devices gets no widget at all.
 */
export function buildRings(battery: SystemStatus["battery"], devices: DeviceBattery[]): (Ring | null)[] | null {
  const rings: Ring[] = [];
  if (battery) rings.push({ kind: "laptop", name: "Este equipo", percent: battery.percent, charging: battery.charging || battery.plugged });
  for (const d of devices) rings.push({ kind: d.kind, name: d.name, percent: d.percent, charging: false });
  if (rings.length === 0) return null;
  const shown: (Ring | null)[] = rings.slice(0, SLOTS);
  while (shown.length < SLOTS) shown.push(null);
  return shown;
}

export function ringTone(r: Pick<Ring, "percent" | "charging">): "charging" | "low" | "normal" {
  if (r.charging) return "charging";
  return r.percent <= 20 ? "low" : "normal";
}
