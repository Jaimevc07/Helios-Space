/**
 * Tasks on the calendar (date, time, reminders) and the pomodoro cycle. Pure logic: the widgets, the panel
 * window and the calendar card share it; one window (see Ticker.tsx) fires the reminders and the phase changes.
 */
import { timerReset, type PomoPhase, type TimerState, type Todo } from "./widgets";

// ───────────── Dates ─────────────

const pad = (n: number) => String(n).padStart(2, "0");

/** Local date as AAAA-MM-DD. */
export function ymd(d: Date): string {
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

/** AAAA-MM-DD → local midnight. */
export function parseYmd(s: string): Date {
  const [y, m, d] = s.split("-").map(Number);
  return new Date(y, m - 1, d);
}

/** "09:05" → "9:05". */
export function shortTime(hhmm: string): string {
  const [h, m] = hhmm.split(":");
  return `${Number(h)}:${m}`;
}

const MONTHS = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"];

/** When it is due, for a chip: "Hoy 9:05", "Mañana", "Ayer 18:00", "24 dic"; "" without a date. */
export function formatWhen(t: Todo, now: number): string {
  if (!t.date) return "";
  const day = parseYmd(t.date);
  const today = new Date(now);
  today.setHours(0, 0, 0, 0);
  const diff = Math.round((day.getTime() - today.getTime()) / 86_400_000);
  const name = diff === 0 ? "Hoy" : diff === 1 ? "Mañana" : diff === -1 ? "Ayer" : `${day.getDate()} ${MONTHS[day.getMonth()]}`;
  return t.time ? `${name} ${shortTime(t.time)}` : name;
}

// ───────────── Tasks ─────────────

/** The moment to remind (ms), or null when it has no date and time. */
export function todoDueAt(t: Todo): number | null {
  if (!t.date || !t.time) return null;
  const [h, m] = t.time.split(":").map(Number);
  const d = parseYmd(t.date);
  d.setHours(h, m, 0, 0);
  return d.getTime();
}

/** Tasks of one day (AAAA-MM-DD), by time; the ones without a time last. */
export function todosOn(list: Todo[], day: string): Todo[] {
  return list.filter((t) => t.date === day).sort((a, b) => (a.time ?? "99").localeCompare(b.time ?? "99"));
}

/** Change a task; `null` removes the date or the time. A new date or time arms the reminder again. */
export function updateTodo(list: Todo[], id: string, patch: { text?: string; done?: boolean; date?: string | null; time?: string | null }): Todo[] {
  return list.map((t) => {
    if (t.id !== id) return t;
    const n: Todo = { ...t };
    if (patch.text !== undefined) n.text = patch.text;
    if (patch.done !== undefined) n.done = patch.done;
    if (patch.date !== undefined || patch.time !== undefined) {
      n.reminded = false;
      if (patch.date === null) delete n.date;
      else if (patch.date !== undefined) n.date = patch.date;
      if (patch.time === null || !n.date) delete n.time;
      else if (patch.time !== undefined) n.time = patch.time;
    }
    return n;
  });
}

/** Missed by more than this, a reminder is dropped (Helios was off): no flood of old ones. */
const STALE_REMINDER = 24 * 3600_000;

/** Pending tasks whose time has come and that weren't reminded yet. */
export function dueReminders(list: Todo[], now: number): Todo[] {
  return list.filter((t) => {
    const at = todoDueAt(t);
    return !t.done && !t.reminded && at !== null && at <= now && now - at < STALE_REMINDER;
  });
}

export function markReminded(list: Todo[], ids: string[]): Todo[] {
  return list.map((t) => (ids.includes(t.id) ? { ...t, reminded: true } : t));
}

// ───────────── Pomodoro ─────────────

/** Minutes of each phase, and a long break after every `every` focus rounds. */
export interface PomoSettings {
  focus: number;
  short: number;
  long: number;
  every: number;
}

export const POMO_DEFAULT: PomoSettings = { focus: 25, short: 5, long: 15, every: 4 };

export const PHASE_NAMES: Record<PomoPhase, string> = { focus: "Enfoque", short: "Descanso corto", long: "Descanso largo" };

/** Pomodoros finished per day: { "2026-12-13": 3 }. */
export type PomoLog = Record<string, number>;

/** Seen this late, the next phase doesn't start by itself (nobody was there). */
const STALE_PHASE = 60_000;

export function phaseSecs(phase: PomoPhase, s: PomoSettings): number {
  return Math.round(s[phase] * 60);
}

/** Stopped at the start of `phase` (pomodoro mode on). */
export function pomoSetPhase(t: TimerState, phase: PomoPhase, s: PomoSettings): TimerState {
  const secs = phaseSecs(phase, s);
  return { duration: secs, left: secs, endsAt: null, mode: "pomodoro", phase, streak: t.mode === "pomodoro" ? (t.streak ?? 0) : 0 };
}

/**
 * The countdown reached zero. Simple timer: back to its duration, ringing. Pomodoro: the next phase (short break,
 * or long every `every` focus rounds; focus after a break) starts right away, counted from when the last one ended
 * — so every window computing it gets the same result. `ended` says what finished.
 */
export function pomoFinish(t: TimerState, s: PomoSettings, now: number): { next: TimerState; ended: PomoPhase | "timer" } {
  if (t.mode !== "pomodoro") return { next: { ...timerReset(t), rang: true }, ended: "timer" };
  const phase = t.phase ?? "focus";
  let streak = t.streak ?? 0;
  let nextPhase: PomoPhase;
  if (phase === "focus") {
    streak += 1;
    nextPhase = streak % s.every === 0 ? "long" : "short";
  } else {
    if (phase === "long") streak = 0;
    nextPhase = "focus";
  }
  const secs = phaseSecs(nextPhase, s);
  const ended = t.endsAt ?? now;
  const start = now - ended < STALE_PHASE;
  return {
    next: { duration: secs, left: secs, endsAt: start ? ended + secs * 1000 : null, mode: "pomodoro", phase: nextPhase, streak },
    ended: phase,
  };
}
