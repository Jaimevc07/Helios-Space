/** Desktop widgets: registry and the pure logic behind them (timer, to-do list, network speed). */

/** Every widget, in gallery order (must match KINDS in src-tauri/src/widget.rs). */
export const WIDGET_KINDS = ["clock", "battery", "sound", "brightness", "internet", "weather", "timer", "todo", "notes"] as const;
export type WidgetKind = (typeof WIDGET_KINDS)[number];

/**
 * Card size in CSS px: whole grid cells, like a phone (small 1×1, battery 2×1, to-do and notes 2×2). Must match
 * `size` in src-tauri/src/widget_layout.rs: each widget window is exactly its card.
 */
export const WIDGET_SIZES: Record<WidgetKind, { w: number; h: number }> = {
  clock: { w: 310, h: 149 }, // its default style; the clock sizes itself by style (lib/clock.ts)
  battery: { w: 310, h: 149 },
  sound: { w: 149, h: 149 },
  brightness: { w: 149, h: 149 },
  internet: { w: 149, h: 149 },
  weather: { w: 149, h: 149 },
  timer: { w: 149, h: 149 },
  todo: { w: 310, h: 310 },
  notes: { w: 310, h: 310 },
};

export const WIDGET_NAMES: Record<WidgetKind, string> = {
  clock: "Reloj",
  battery: "Baterías",
  sound: "Sonido",
  brightness: "Brillo",
  internet: "Internet",
  weather: "Tiempo",
  timer: "Temporizador",
  todo: "Tareas",
  notes: "Notas",
};

export function isWidgetKind(s: string): s is WidgetKind {
  return (WIDGET_KINDS as readonly string[]).includes(s);
}

// ───────────── Internet ─────────────

const num = new Intl.NumberFormat("es-CO", { maximumFractionDigits: 1 });

/** Bytes per second, human-sized. */
export function formatRate(bps: number): string {
  const v = Math.max(0, bps);
  if (v < 1024) return `${Math.round(v)} B/s`;
  if (v < 1024 * 1024) return `${num.format(v / 1024)} KB/s`;
  return `${num.format(v / 1024 / 1024)} MB/s`;
}

// ───────────── Timer ─────────────

export type PomoPhase = "focus" | "short" | "long";

/**
 * `duration` and `left` in seconds; `endsAt` (ms timestamp) while running, null when stopped or paused.
 * Pomodoro mode adds the phase and how many focus rounds are done in the current set (see planner.ts).
 * `rang`: it just finished and no one has touched it yet (the widget lights up).
 */
export interface TimerState {
  duration: number;
  left: number;
  endsAt: number | null;
  mode?: "timer" | "pomodoro";
  phase?: PomoPhase;
  streak?: number;
  rang?: boolean;
}

export const TIMER_DEFAULT: TimerState = { duration: 5 * 60, left: 5 * 60, endsAt: null };

export function timerLeft(t: TimerState, now: number): number {
  return t.endsAt === null ? t.left : Math.max(0, (t.endsAt - now) / 1000);
}

export function timerStart(t: TimerState, now: number): TimerState {
  const left = t.left > 0 ? t.left : t.duration;
  return { ...t, left, endsAt: now + left * 1000 };
}

export function timerPause(t: TimerState, now: number): TimerState {
  return { ...t, left: Math.ceil(timerLeft(t, now)), endsAt: null };
}

export function timerReset(t: TimerState): TimerState {
  const { rang: _rang, ...rest } = t;
  return { ...rest, left: t.duration, endsAt: null };
}

/**
 * ± seconds: running, it stretches the countdown; paused, it adds to what is left; idle, it changes the duration
 * (at least a minute).
 */
export function timerAdd(t: TimerState, secs: number, now: number): TimerState {
  if (t.endsAt !== null) return { ...t, duration: t.duration + secs, endsAt: Math.max(now, t.endsAt + secs * 1000) };
  if (t.left < t.duration) return { ...t, duration: t.duration + secs, left: Math.max(0, t.left + secs), endsAt: null };
  const duration = Math.min(99 * 60, Math.max(60, t.duration + secs));
  return { ...t, duration, left: duration, endsAt: null };
}

/** m:ss, or h:mm:ss from an hour; partial seconds count as a whole one (a countdown shows 0:00 only at the end). */
export function formatClock(secs: number): string {
  const s = Math.ceil(Math.max(0, secs));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const ss = String(s % 60).padStart(2, "0");
  return h ? `${h}:${String(m).padStart(2, "0")}:${ss}` : `${m}:${ss}`;
}

// ───────────── To-do ─────────────

/** `date` (local AAAA-MM-DD) puts it on the calendar; with `time` (HH:MM) too, Helios reminds you then. */
export interface Todo {
  id: string;
  text: string;
  done: boolean;
  date?: string;
  time?: string;
  /** The reminder was already shown. */
  reminded?: boolean;
}

export function addTodo(list: Todo[], text: string, id: string, when: { date?: string; time?: string } = {}): Todo[] {
  const t = text.trim();
  if (!t) return list;
  const todo: Todo = { id, text: t, done: false };
  if (when.date) {
    todo.date = when.date;
    if (when.time) todo.time = when.time;
  }
  return [todo, ...list];
}

export function toggleTodo(list: Todo[], id: string): Todo[] {
  return list.map((t) => (t.id === id ? { ...t, done: !t.done } : t));
}

export function removeTodo(list: Todo[], id: string): Todo[] {
  return list.filter((t) => t.id !== id);
}

export function clearDone(list: Todo[]): Todo[] {
  return list.filter((t) => !t.done);
}
