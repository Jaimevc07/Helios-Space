import { describe, expect, it } from "vitest";
import { batteryState, batteryText, formatRemaining, monthGrid, sameDay, signalBars } from "./topbar";

const bat = (over: Partial<{ percent: number; charging: boolean; plugged: boolean; remainingMin: number | null; saver: boolean }> = {}) => ({
  percent: 60,
  charging: false,
  plugged: false,
  remainingMin: 150,
  saver: false,
  ...over,
});

describe("monthGrid", () => {
  it("6 semanas de lunes a domingo que cubren el mes", () => {
    const g = monthGrid(2026, 11); // diciembre 2026: empieza martes
    expect(g).toHaveLength(6);
    expect(g.every((w) => w.length === 7)).toBe(true);
    expect(g[0][0]).toEqual(new Date(2026, 10, 30)); // lunes 30 nov
    expect(g[0][1]).toEqual(new Date(2026, 11, 1));
    expect(g.flat().filter((d) => d.getMonth() === 11)).toHaveLength(31);
    expect(g.every((w) => w[0].getDay() === 1 && w[6].getDay() === 0)).toBe(true);
  });

  it("un mes que empieza en lunes arranca ese mismo día", () => {
    expect(monthGrid(2026, 5)[0][0]).toEqual(new Date(2026, 5, 1)); // 1 jun 2026 es lunes
  });

  it("sameDay ignora la hora", () => {
    expect(sameDay(new Date(2026, 0, 1, 23, 59), new Date(2026, 0, 1, 0, 1))).toBe(true);
    expect(sameDay(new Date(2026, 0, 1), new Date(2026, 0, 2))).toBe(false);
  });
});

describe("batería", () => {
  it("estado por prioridad: cargando > lleno enchufado > crítica > baja > ahorro > normal", () => {
    expect(batteryState(bat({ charging: true, percent: 5 }))).toBe("charging");
    expect(batteryState(bat({ plugged: true, percent: 100 }))).toBe("full");
    expect(batteryState(bat({ percent: 8, saver: true }))).toBe("critical");
    expect(batteryState(bat({ percent: 20 }))).toBe("low");
    expect(batteryState(bat({ saver: true }))).toBe("saver");
    expect(batteryState(bat())).toBe("normal");
  });

  it("texto para el título y la tarjeta", () => {
    expect(batteryText(bat({ charging: true }))).toBe("Cargando");
    expect(batteryText(bat({ plugged: true, percent: 100 }))).toBe("Conectada · cargada");
    expect(batteryText(bat({ remainingMin: 135 }))).toBe("Quedan 2 h 15 min");
    expect(batteryText(bat({ remainingMin: 135, saver: true }))).toBe("Ahorro de energía · quedan 2 h 15 min");
    expect(batteryText(bat({ remainingMin: null }))).toBe("Con batería");
  });

  it("formatRemaining", () => {
    expect(formatRemaining(45)).toBe("45 min");
    expect(formatRemaining(60)).toBe("1 h 0 min");
  });
});

describe("signalBars", () => {
  it("0–3 barras", () => {
    expect(signalBars(90)).toBe(3);
    expect(signalBars(50)).toBe(2);
    expect(signalBars(20)).toBe(1);
    expect(signalBars(5)).toBe(0);
  });
});
