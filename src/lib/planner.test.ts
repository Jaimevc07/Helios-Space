import { describe, expect, it } from "vitest";
import {
  dueReminders,
  formatWhen,
  markReminded,
  POMO_DEFAULT,
  pomoFinish,
  pomoSetPhase,
  todoDueAt,
  todosOn,
  updateTodo,
  ymd,
} from "./planner";
import { addTodo, TIMER_DEFAULT, type TimerState, type Todo } from "./widgets";

const at = (y: number, m: number, d: number, h = 0, min = 0) => new Date(y, m - 1, d, h, min).getTime();

describe("tareas con fecha", () => {
  it("ymd da la fecha local AAAA-MM-DD", () => {
    expect(ymd(new Date(2026, 0, 5))).toBe("2026-01-05");
  });

  it("addTodo guarda fecha y hora si se dan", () => {
    const [t] = addTodo([], "  pagar luz ", "a", { date: "2026-12-14", time: "09:30" });
    expect(t).toEqual({ id: "a", text: "pagar luz", done: false, date: "2026-12-14", time: "09:30" });
  });

  it("todoDueAt solo con fecha y hora", () => {
    expect(todoDueAt({ id: "a", text: "x", done: false, date: "2026-12-14", time: "09:30" })).toBe(at(2026, 12, 14, 9, 30));
    expect(todoDueAt({ id: "a", text: "x", done: false, date: "2026-12-14" })).toBeNull();
    expect(todoDueAt({ id: "a", text: "x", done: false })).toBeNull();
  });

  it("todosOn filtra por día y ordena por hora (sin hora al final)", () => {
    const list: Todo[] = [
      { id: "1", text: "b", done: false, date: "2026-12-14" },
      { id: "2", text: "a", done: false, date: "2026-12-14", time: "18:00" },
      { id: "3", text: "c", done: false, date: "2026-12-15", time: "08:00" },
      { id: "4", text: "d", done: false, date: "2026-12-14", time: "07:00" },
    ];
    expect(todosOn(list, "2026-12-14").map((t) => t.id)).toEqual(["4", "2", "1"]);
  });

  it("updateTodo vuelve a armar el recordatorio si cambia la fecha o la hora", () => {
    const list: Todo[] = [{ id: "1", text: "a", done: false, date: "2026-12-14", time: "09:00", reminded: true }];
    expect(updateTodo(list, "1", { text: "b" })[0].reminded).toBe(true);
    expect(updateTodo(list, "1", { time: "10:00" })[0]).toEqual({ id: "1", text: "a", done: false, date: "2026-12-14", time: "10:00", reminded: false });
  });

  it("updateTodo quita la fecha y la hora con null", () => {
    const list: Todo[] = [{ id: "1", text: "a", done: false, date: "2026-12-14", time: "09:00" }];
    expect(updateTodo(list, "1", { date: null, time: null })[0]).toEqual({ id: "1", text: "a", done: false, reminded: false });
  });
});

describe("recordatorios", () => {
  const list: Todo[] = [
    { id: "ya", text: "a", done: false, date: "2026-12-14", time: "09:00" },
    { id: "luego", text: "b", done: false, date: "2026-12-14", time: "11:00" },
    { id: "hecha", text: "c", done: true, date: "2026-12-14", time: "08:00" },
    { id: "avisada", text: "d", done: false, date: "2026-12-14", time: "08:00", reminded: true },
    { id: "vieja", text: "e", done: false, date: "2026-12-10", time: "08:00" },
    { id: "sinhora", text: "f", done: false, date: "2026-12-14" },
  ];

  it("avisa las pendientes que ya llegaron, no las de hace más de un día", () => {
    expect(dueReminders(list, at(2026, 12, 14, 10)).map((t) => t.id)).toEqual(["ya"]);
  });

  it("markReminded las marca", () => {
    const out = markReminded(list, ["ya"]);
    expect(out.find((t) => t.id === "ya")!.reminded).toBe(true);
    expect(dueReminders(out, at(2026, 12, 14, 10))).toEqual([]);
  });

  it("formatWhen dice hoy, mañana, ayer o la fecha", () => {
    const now = at(2026, 12, 14, 10);
    expect(formatWhen({ id: "", text: "", done: false, date: "2026-12-14", time: "09:05" }, now)).toBe("Hoy 9:05");
    expect(formatWhen({ id: "", text: "", done: false, date: "2026-12-15" }, now)).toBe("Mañana");
    expect(formatWhen({ id: "", text: "", done: false, date: "2026-12-13", time: "18:00" }, now)).toBe("Ayer 18:00");
    expect(formatWhen({ id: "", text: "", done: false, date: "2026-12-24" }, now)).toBe("24 dic");
    expect(formatWhen({ id: "", text: "", done: false }, now)).toBe("");
  });
});

describe("pomodoro", () => {
  const s = POMO_DEFAULT;
  const focus = (endsAt: number, streak = 0): TimerState => ({ duration: 1500, left: 1500, endsAt, mode: "pomodoro", phase: "focus", streak });

  it("el temporizador simple termina y se reinicia avisando", () => {
    const t: TimerState = { ...TIMER_DEFAULT, endsAt: 1000 };
    const r = pomoFinish(t, s, 1000);
    expect(r.ended).toBe("timer");
    expect(r.next).toEqual({ duration: 300, left: 300, endsAt: null, rang: true });
  });

  it("tras un enfoque empieza solo el descanso corto, desde donde terminó", () => {
    const r = pomoFinish(focus(10_000), s, 10_200);
    expect(r.ended).toBe("focus");
    expect(r.next).toMatchObject({ mode: "pomodoro", phase: "short", streak: 1, duration: 300, left: 300, endsAt: 10_000 + 300_000 });
  });

  it("cada 4 enfoques toca el descanso largo", () => {
    const r = pomoFinish(focus(10_000, 3), s, 10_000);
    expect(r.next).toMatchObject({ phase: "long", streak: 4, duration: 900 });
  });

  it("tras un descanso vuelve el enfoque (y tras el largo, la cuenta empieza de nuevo)", () => {
    const after = (phase: "short" | "long", streak: number) =>
      pomoFinish({ duration: 300, left: 300, endsAt: 10_000, mode: "pomodoro", phase, streak }, s, 10_000).next;
    expect(after("short", 1)).toMatchObject({ phase: "focus", streak: 1, duration: 1500, endsAt: 10_000 + 1_500_000 });
    expect(after("long", 4)).toMatchObject({ phase: "focus", streak: 0 });
  });

  it("si nadie lo vio terminar hace rato, la fase siguiente queda lista pero en pausa", () => {
    const r = pomoFinish(focus(10_000), s, 10_000 + 5 * 60_000);
    expect(r.next).toMatchObject({ phase: "short", endsAt: null, left: 300 });
  });

  it("pomoSetPhase cambia de fase detenido, con su duración", () => {
    expect(pomoSetPhase(TIMER_DEFAULT, "long", s)).toEqual({ duration: 900, left: 900, endsAt: null, mode: "pomodoro", phase: "long", streak: 0 });
  });
});
