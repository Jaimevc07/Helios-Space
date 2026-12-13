/** Pure logic behind the top bar: battery state, Wi-Fi bars and the calendar grid. */
import type { SystemStatus } from "./api";

type Battery = NonNullable<SystemStatus["battery"]>;

export type BatteryState = "charging" | "full" | "critical" | "low" | "saver" | "normal";

/** What the battery icon shows, most important first. */
export function batteryState(b: Battery): BatteryState {
  if (b.charging) return "charging";
  if (b.plugged) return "full";
  if (b.percent <= 10) return "critical";
  if (b.percent <= 20) return "low";
  if (b.saver) return "saver";
  return "normal";
}

export function formatRemaining(min: number): string {
  const h = Math.floor(min / 60);
  const m = min % 60;
  return h ? `${h} h ${m} min` : `${m} min`;
}

/** One line about the battery, for the title and the card. */
export function batteryText(b: Battery): string {
  if (b.charging) return "Cargando";
  if (b.plugged) return "Conectada · cargada";
  const left = b.remainingMin != null ? `quedan ${formatRemaining(b.remainingMin)}` : null;
  if (b.saver) return left ? `Ahorro de energía · ${left}` : "Ahorro de energía";
  return left ? left.charAt(0).toUpperCase() + left.slice(1) : "Con batería";
}

/** Wi-Fi signal quality (0–100) as 0–3 bars. */
export function signalBars(signal: number): number {
  return signal >= 75 ? 3 : signal >= 45 ? 2 : signal >= 15 ? 1 : 0;
}

/** Six weeks, Monday to Sunday, covering `month` (0–11) of `year`. */
export function monthGrid(year: number, month: number): Date[][] {
  const first = new Date(year, month, 1);
  const offset = (first.getDay() + 6) % 7; // days since Monday
  const weeks: Date[][] = [];
  for (let w = 0; w < 6; w++) {
    const week: Date[] = [];
    for (let d = 0; d < 7; d++) week.push(new Date(year, month, 1 - offset + w * 7 + d));
    weeks.push(week);
  }
  return weeks;
}

export function sameDay(a: Date, b: Date): boolean {
  return a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate();
}
