/**
 * The clock widget: ten typographic styles that sit on the wallpaper (like a lock screen), and the pure logic
 * behind them. `wide` styles take 2×1 cells, the others 1×1 (must match CLOCK_STYLES in widget_layout.rs).
 */

export const CLOCK_STYLES = [
  { id: "glass-stack", name: "Apilado sobre vidrio", wide: false },
  { id: "lock", name: "Pantalla de bloqueo", wide: true },
  { id: "date-top", name: "Fecha arriba", wide: true },
  { id: "dark-glass", name: "Vidrio oscuro", wide: true },
  { id: "outline", name: "Contorno", wide: true },
  { id: "white-stack", name: "Apilado blanco", wide: false },
  { id: "split", name: "Partido", wide: true },
  { id: "hands", name: "Agujas flotantes", wide: false },
  { id: "words", name: "Palabras", wide: true },
  { id: "seconds", name: "Con segundos", wide: true },
] as const;

export type ClockStyle = (typeof CLOCK_STYLES)[number]["id"];

export const DEFAULT_CLOCK_STYLE: ClockStyle = "lock";

export function isClockStyle(s: unknown): s is ClockStyle {
  return CLOCK_STYLES.some((x) => x.id === s);
}

export function clockStyleWide(s: ClockStyle): boolean {
  return CLOCK_STYLES.find((x) => x.id === s)?.wide ?? true;
}

/** The style `step` places after `current` (wraps around both ways). */
export function nextClockStyle(current: string, step: number): ClockStyle {
  const n = CLOCK_STYLES.length;
  const i = Math.max(0, CLOCK_STYLES.findIndex((s) => s.id === current));
  return CLOCK_STYLES[(((i + step) % n) + n) % n].id;
}

/** Angles (degrees, clockwise from 12) of the hour, minute and second hands. */
export function handAngles(d: Date): { hour: number; minute: number; second: number } {
  const s = d.getSeconds();
  const m = d.getMinutes() + s / 60;
  const h = (d.getHours() % 12) + m / 60;
  return { hour: h * 30, minute: m * 6, second: s * 6 };
}

const pad = (n: number) => String(n).padStart(2, "0");
const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

/**
 * Everything the faces show. `h24`: "18:34"; otherwise "6:34" (stacked faces keep two digits: "06"). Dates in
 * Spanish: `long` "Martes, 15 de diciembre de 2026", `short` "Martes, 15 de diciembre".
 */
export function clockParts(d: Date, h24: boolean) {
  const hour = h24 ? d.getHours() : d.getHours() % 12 || 12;
  return {
    hh: h24 ? pad(hour) : String(hour),
    hh2: pad(hour),
    mm: pad(d.getMinutes()),
    ss: pad(d.getSeconds()),
    ampm: d.getHours() < 12 ? "a. m." : "p. m.",
    long: cap(d.toLocaleDateString("es-CO", { weekday: "long", day: "numeric", month: "long", year: "numeric" })),
    short: cap(d.toLocaleDateString("es-CO", { weekday: "long", day: "numeric", month: "long" })),
    weekday: cap(d.toLocaleDateString("es-CO", { weekday: "long" })),
    day: String(d.getDate()),
    dayMonth: d.toLocaleDateString("es-CO", { day: "numeric", month: "long" }),
  };
}

const HOURS = ["doce", "una", "dos", "tres", "cuatro", "cinco", "seis", "siete", "ocho", "nueve", "diez", "once"];
const PAST: Record<number, string> = { 5: "cinco", 10: "diez", 15: "cuarto", 20: "veinte", 25: "veinticinco", 30: "media" };

/**
 * The time in Spanish words, to the nearest five minutes, in three lines: ["Son las", "tres", "y cuarto"],
 * ["Es la", "una", "en punto"], ["Son las", "cinco", "menos diez"] (from :35 it counts down to the next hour).
 */
export function timeInWords(d: Date): [string, string, string] {
  let h = d.getHours() % 12;
  let m = Math.round((d.getMinutes() + d.getSeconds() / 60) / 5) * 5;
  if (m === 60) {
    m = 0;
    h = (h + 1) % 12;
  }
  let tail: string;
  if (m === 0) tail = "en punto";
  else if (m <= 30) tail = `y ${PAST[m]}`;
  else {
    tail = `menos ${PAST[60 - m]}`;
    h = (h + 1) % 12;
  }
  return [h === 1 ? "Es la" : "Son las", HOURS[h], tail];
}
