import { describe, expect, it } from "vitest";
import { clickAction, dockLabel } from "./taskSwitch";
import type { RunningApp } from "./api";

const app = (...hwnds: number[]): RunningApp => ({
  exe: "c:\\x.exe",
  icon: "c:\\x.exe",
  name: "x",
  windows: hwnds.map((hwnd) => ({ hwnd, title: `w${hwnd}`, minimized: false })),
});

describe("clickAction (como la barra de tareas)", () => {
  it("si no está abierta, la lanza", () => {
    expect(clickAction(undefined, 0)).toEqual({ kind: "launch" });
    expect(clickAction(app(), 0)).toEqual({ kind: "launch" });
  });

  it("si está abierta pero no al frente, trae su ventana más reciente", () => {
    expect(clickAction(app(10, 11), 99)).toEqual({ kind: "focus", hwnd: 10 });
  });

  it("si ya está al frente con una sola ventana, la minimiza", () => {
    expect(clickAction(app(10), 10)).toEqual({ kind: "minimize", hwnd: 10 });
  });

  it("si ya está al frente con varias ventanas, rota a la siguiente", () => {
    expect(clickAction(app(10, 11, 12), 10)).toEqual({ kind: "focus", hwnd: 12 });
  });
});

describe("dockLabel", () => {
  it("una ventana: nombre — título", () => {
    expect(dockLabel("Chrome", app(1))).toBe("Chrome — w1");
  });
  it("varias: dice cuántas", () => {
    expect(dockLabel("Chrome", app(1, 2, 3))).toBe("Chrome — 3 ventanas");
  });
  it("sin ventanas: solo el nombre", () => {
    expect(dockLabel("Chrome", undefined)).toBe("Chrome");
  });
});
