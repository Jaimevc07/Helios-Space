import { describe, expect, it } from "vitest";
import { CLOCK_STYLES, clockParts, clockStyleWide, handAngles, isClockStyle, nextClockStyle, timeInWords } from "./clock";

const at = (h: number, m: number, s = 0) => new Date(2026, 11, 15, h, m, s);

describe("estilos del reloj", () => {
  it("son diez y distintos, tres pequeños y siete anchos", () => {
    expect(CLOCK_STYLES).toHaveLength(10);
    expect(new Set(CLOCK_STYLES.map((s) => s.id)).size).toBe(10);
    expect(CLOCK_STYLES.filter((s) => !s.wide).map((s) => s.id)).toEqual(["glass-stack", "white-stack", "hands"]);
    expect(clockStyleWide("lock")).toBe(true);
    expect(clockStyleWide("hands")).toBe(false);
  });

  it("las flechas dan la vuelta en los dos sentidos", () => {
    expect(nextClockStyle("glass-stack", 1)).toBe("lock");
    expect(nextClockStyle("glass-stack", -1)).toBe("seconds");
    expect(nextClockStyle("seconds", 1)).toBe("glass-stack");
    expect(nextClockStyle("desconocido", 1)).toBe("lock");
    expect(isClockStyle("outline")).toBe(true);
    expect(isClockStyle("classic")).toBe(false);
  });
});

describe("agujas", () => {
  it("3:00 en punto y la hora avanza con los minutos", () => {
    expect(handAngles(at(15, 0))).toEqual({ hour: 90, minute: 0, second: 0 });
    expect(handAngles(at(9, 30)).hour).toBe(285);
  });
});

describe("hora y fecha", () => {
  it("24 horas como en las imágenes de referencia", () => {
    const p = clockParts(at(18, 34, 7), true);
    expect([p.hh, p.mm, p.ss]).toEqual(["18", "34", "07"]);
    expect(clockParts(at(9, 5), true).hh).toBe("09");
  });

  it("12 horas como la barra superior; los apilados conservan dos dígitos", () => {
    const p = clockParts(at(18, 34), false);
    expect([p.hh, p.hh2, p.ampm]).toEqual(["6", "06", "p. m."]);
    expect(clockParts(at(0, 10), false).hh).toBe("12");
  });

  it("fechas en español", () => {
    const p = clockParts(at(18, 34), true);
    expect(p.long).toBe("Martes, 15 de diciembre de 2026");
    expect(p.short).toBe("Martes, 15 de diciembre");
    expect(p.weekday).toBe("Martes");
  });
});

describe("hora en palabras", () => {
  it("en punto, y cuarto, y media", () => {
    expect(timeInWords(at(15, 0))).toEqual(["Son las", "tres", "en punto"]);
    expect(timeInWords(at(15, 15))).toEqual(["Son las", "tres", "y cuarto"]);
    expect(timeInWords(at(15, 30))).toEqual(["Son las", "tres", "y media"]);
  });

  it("la una va en singular", () => {
    expect(timeInWords(at(13, 10))).toEqual(["Es la", "una", "y diez"]);
    expect(timeInWords(at(0, 50))).toEqual(["Es la", "una", "menos diez"]);
  });

  it("desde y treinta y cinco cuenta hacia la hora siguiente, y redondea a cinco minutos", () => {
    expect(timeInWords(at(16, 45))).toEqual(["Son las", "cinco", "menos cuarto"]);
    expect(timeInWords(at(15, 58))).toEqual(["Son las", "cuatro", "en punto"]);
  });
});
