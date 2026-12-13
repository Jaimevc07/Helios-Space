import { describe, expect, it } from "vitest";
import { buildRings, ringTone, SLOTS } from "./batteryRings";
import type { DeviceBattery, SystemStatus } from "./api";

const laptop: SystemStatus["battery"] = { percent: 77, charging: false, plugged: false, remainingMin: 200, saver: false };
const buds: DeviceBattery = { name: "Buds", percent: 24, kind: "audio" };
const mouse: DeviceBattery = { name: "Mouse", percent: 90, kind: "mouse" };

describe("buildRings", () => {
  it("portátil: el anillo de la batería va primero, luego los dispositivos", () => {
    const r = buildRings(laptop, [buds, mouse]);
    expect(r?.map((x) => x?.kind ?? null)).toEqual(["laptop", "audio", "mouse", null]);
    expect(r?.[0]?.percent).toBe(77);
  });

  it("escritorio (sin batería): solo los dispositivos Bluetooth", () => {
    const r = buildRings(null, [buds]);
    expect(r?.map((x) => x?.kind ?? null)).toEqual(["audio", null, null, null]);
  });

  it("escritorio sin dispositivos: no hay widget", () => {
    expect(buildRings(null, [])).toBeNull();
  });

  it("siempre llena hasta SLOTS anillos y nunca pasa de ahí", () => {
    expect(buildRings(laptop, [])).toHaveLength(SLOTS);
    const many = Array.from({ length: 6 }, (_, i) => ({ ...mouse, name: `m${i}` }));
    expect(buildRings(laptop, many)).toHaveLength(SLOTS);
  });

  it("marca la carga del portátil, también enchufado y ya lleno", () => {
    expect(buildRings({ ...laptop, charging: true }, [])?.[0]?.charging).toBe(true);
    expect(buildRings({ ...laptop, percent: 100, plugged: true }, [])?.[0]?.charging).toBe(true);
    expect(buildRings(laptop, [])?.[0]?.charging).toBe(false);
  });
});

describe("ringTone", () => {
  it("verde cargando, rojo con 20 % o menos, blanco si no", () => {
    expect(ringTone({ percent: 10, charging: true })).toBe("charging");
    expect(ringTone({ percent: 20, charging: false })).toBe("low");
    expect(ringTone({ percent: 21, charging: false })).toBe("normal");
  });
});
