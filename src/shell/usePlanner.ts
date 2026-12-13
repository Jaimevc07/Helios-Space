import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { listen } from "@tauri-apps/api/event";
import { api } from "../lib/api";
import { dueReminders, formatWhen, markReminded, PHASE_NAMES, POMO_DEFAULT, pomoFinish, ymd, type PomoLog, type PomoSettings } from "../lib/planner";
import { TIMER_DEFAULT, type TimerState, type Todo } from "../lib/widgets";
import { readStored, useStored, writeStored } from "./widgets/useStored";

/** Where everything lives (localStorage, shared by every Helios window). */
export const KEYS = {
  todos: "helios.todo",
  timer: "helios.timer",
  pomo: "helios.pomo",
  pomoLog: "helios.pomo.log",
  pomoTask: "helios.pomo.task",
} as const;

export const useTodos = () => useStored<Todo[]>(KEYS.todos, []);
export const useTimer = () => useStored<TimerState>(KEYS.timer, TIMER_DEFAULT);
export const usePomoSettings = () => useStored<PomoSettings>(KEYS.pomo, POMO_DEFAULT);
export const usePomoLog = () => useStored<PomoLog>(KEYS.pomoLog, {});

export function newId() {
  return `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
}

/** One check: reminders that are due, and a countdown that reached zero (next pomodoro phase). */
function tick() {
  const now = Date.now();

  const todos = readStored<Todo[]>(KEYS.todos, []);
  const due = dueReminders(todos, now);
  if (due.length) {
    writeStored(KEYS.todos, markReminded(todos, due.map((t) => t.id)));
    for (const t of due) api.notify(`Recordatorio · ${formatWhen(t, now)}`, t.text).catch(() => {});
  }

  const timer = readStored<TimerState>(KEYS.timer, TIMER_DEFAULT);
  if (timer.endsAt !== null && now >= timer.endsAt) {
    const settings = readStored<PomoSettings>(KEYS.pomo, POMO_DEFAULT);
    const { next, ended } = pomoFinish(timer, settings, now);
    writeStored(KEYS.timer, next);
    const mins = Math.round(next.duration / 60);
    if (ended === "timer") {
      api.notify("Temporizador", "¡Tiempo cumplido!").catch(() => {});
    } else if (ended === "focus") {
      const log = readStored<PomoLog>(KEYS.pomoLog, {});
      const day = ymd(new Date(timer.endsAt));
      writeStored(KEYS.pomoLog, { ...log, [day]: (log[day] ?? 0) + 1 });
      api.notify("Pomodoro terminado", `${PHASE_NAMES[next.phase ?? "short"]}: ${mins} min`).catch(() => {});
    } else {
      api.notify("Se acabó el descanso", `${PHASE_NAMES.focus}: ${mins} min`).catch(() => {});
    }
  }
}

/**
 * Fires task reminders and timer / pomodoro endings. Runs in exactly one window, always open while Helios runs:
 * the primary top bar in desktop mode, the main window in windowed mode.
 */
export function usePlannerTicker() {
  const label = getCurrentWindow().label;
  const [desktop, setDesktop] = useState<boolean | null>(null);
  useEffect(() => {
    api.desktopMode().then(setDesktop, () => {});
    const un = listen<boolean>("desktop-mode", (e) => setDesktop(e.payload));
    return () => void un.then((f) => f());
  }, []);
  const active = desktop !== null && (desktop ? label === "topbar" : label === "main");

  useEffect(() => {
    if (!active) return;
    tick();
    const id = setInterval(tick, 1000);
    return () => clearInterval(id);
  }, [active]);
}
