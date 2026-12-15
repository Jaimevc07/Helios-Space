import { describe, expect, it } from "vitest";
import {
  addTodo,
  clearDone,
  formatClock,
  formatRate,
  removeTodo,
  timerAdd,
  timerLeft,
  timerPause,
  timerReset,
  timerStart,
  toggleTodo,
  WIDGET_KINDS,
  WIDGET_SIZES,
  type TimerState,
} from "./widgets";

describe("formatRate", () => {
  it("usa la unidad que corresponde", () => {
    expect(formatRate(0)).toBe("0 B/s");
    expect(formatRate(512)).toBe("512 B/s");
    expect(formatRate(1536)).toBe("1,5 KB/s");
    expect(formatRate(12 * 1024 * 1024)).toBe("12 MB/s");
  });
  it("nunca negativo (contador reiniciado o adaptador nuevo)", () => {
    expect(formatRate(-50)).toBe("0 B/s");
  });
});

describe("formatClock", () => {
  it("mm:ss y h:mm:ss", () => {
    expect(formatClock(0)).toBe("0:00");
    expect(formatClock(65)).toBe("1:05");
    expect(formatClock(3600 + 61)).toBe("1:01:01");
  });
  it("redondea hacia arriba los segundos que faltan", () => {
    expect(formatClock(4.2)).toBe("0:05");
  });
});

describe("temporizador", () => {
  const idle: TimerState = { duration: 300, left: 300, endsAt: null };

  it("inicia, corre y pausa conservando lo que falta", () => {
    const run = timerStart(idle, 1000);
    expect(run.endsAt).toBe(1000 + 300_000);
    expect(timerLeft(run, 61_000)).toBe(240);
    const paused = timerPause(run, 61_000);
    expect(paused).toEqual({ duration: 300, left: 240, endsAt: null });
    expect(timerLeft(paused, 999_999)).toBe(240);
  });

  it("no baja de cero", () => {
    expect(timerLeft(timerStart(idle, 0), 10_000_000)).toBe(0);
  });

  it("+ suma un minuto: en reposo cambia la duración, corriendo alarga la cuenta", () => {
    expect(timerAdd(idle, 60, 0)).toEqual({ duration: 360, left: 360, endsAt: null });
    const run = timerStart(idle, 0);
    expect(timerAdd(run, 60, 0).endsAt).toBe(360_000);
  });

  it("+ en pausa suma a lo que falta sin reiniciar", () => {
    expect(timerAdd({ duration: 300, left: 100, endsAt: null }, 60, 0)).toEqual({ duration: 360, left: 160, endsAt: null });
  });

  it("− en reposo nunca baja de un minuto", () => {
    expect(timerAdd({ duration: 60, left: 60, endsAt: null }, -60, 0)).toEqual({ duration: 60, left: 60, endsAt: null });
  });

  it("reiniciar vuelve a la duración", () => {
    expect(timerReset(timerStart(idle, 0))).toEqual(idle);
  });
});

describe("tareas", () => {
  it("agrega arriba, ignora texto vacío, marca, borra y limpia hechas", () => {
    let list = addTodo([], "  Comprar pan ", "a");
    list = addTodo(list, "   ", "b");
    list = addTodo(list, "Llamar", "c");
    expect(list.map((t) => t.text)).toEqual(["Llamar", "Comprar pan"]);
    list = toggleTodo(list, "a");
    expect(list.find((t) => t.id === "a")?.done).toBe(true);
    expect(clearDone(list).map((t) => t.id)).toEqual(["c"]);
    expect(removeTodo(list, "c").map((t) => t.id)).toEqual(["a"]);
  });
});

describe("registro de widgets", () => {
  it("cada widget tiene tamaño (debe coincidir con widget.rs)", () => {
    for (const k of WIDGET_KINDS) expect(WIDGET_SIZES[k]).toBeDefined();
    expect(WIDGET_SIZES.battery).toEqual({ w: 310, h: 149 });
    expect(WIDGET_SIZES.sound).toEqual({ w: 149, h: 149 });
    expect(WIDGET_SIZES.notes).toEqual({ w: 310, h: 310 });
    // Whole grid cells (149 px + 12 px gaps), like widget_layout.rs.
    for (const k of WIDGET_KINDS) {
      const { w, h } = WIDGET_SIZES[k];
      expect([149, 310]).toContain(w);
      expect([149, 310]).toContain(h);
    }
  });
});
