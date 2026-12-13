import { describe, expect, it } from "vitest";
import { applyOrder, moveTo } from "./dockOrder";

describe("applyOrder", () => {
  it("respeta el orden guardado y agrega al final lo nuevo", () => {
    expect(applyOrder(["files", "a", "b", "c"], ["c", "files", "a"])).toEqual(["c", "files", "a", "b"]);
  });

  it("ignora lo guardado que ya no existe (app desanclada)", () => {
    expect(applyOrder(["files", "a"], ["x", "a", "files"])).toEqual(["a", "files"]);
  });

  it("sin orden guardado deja el original", () => {
    expect(applyOrder(["files", "a"], null)).toEqual(["files", "a"]);
  });
});

describe("moveTo", () => {
  it("mueve un elemento a la posición de otro, hacia adelante y hacia atrás", () => {
    expect(moveTo(["a", "b", "c", "d"], "a", "c")).toEqual(["b", "c", "a", "d"]);
    expect(moveTo(["a", "b", "c", "d"], "d", "b")).toEqual(["a", "d", "b", "c"]);
  });

  it("no cambia nada si origen y destino son el mismo o no existen", () => {
    const list = ["a", "b"];
    expect(moveTo(list, "a", "a")).toBe(list);
    expect(moveTo(list, "z", "a")).toBe(list);
  });
});
