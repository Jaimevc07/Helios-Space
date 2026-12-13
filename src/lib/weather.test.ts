import { describe, expect, it } from "vitest";
import { forecastUrl, parseForecast, placeLabel, searchUrl, weatherKind, WEATHER_STALE_MS, isStale } from "./weather";

describe("weatherKind (códigos WMO)", () => {
  it("agrupa los códigos", () => {
    expect(weatherKind(0)).toEqual({ icon: "clear", label: "Despejado" });
    expect(weatherKind(2).icon).toBe("partly");
    expect(weatherKind(3).icon).toBe("cloudy");
    expect(weatherKind(45).icon).toBe("fog");
    expect(weatherKind(53).icon).toBe("drizzle");
    expect(weatherKind(63).icon).toBe("rain");
    expect(weatherKind(81).icon).toBe("rain");
    expect(weatherKind(73).icon).toBe("snow");
    expect(weatherKind(95).icon).toBe("storm");
    expect(weatherKind(999).icon).toBe("cloudy");
  });
});

describe("URLs de Open-Meteo", () => {
  it("búsqueda de ciudad en español", () => {
    expect(searchUrl("San José")).toBe("https://geocoding-api.open-meteo.com/v1/search?name=San%20Jos%C3%A9&count=6&language=es&format=json");
  });
  it("pronóstico con la zona horaria del lugar", () => {
    const u = new URL(forecastUrl({ name: "Bogotá", lat: 4.61, lon: -74.08 }));
    expect(u.searchParams.get("latitude")).toBe("4.61");
    expect(u.searchParams.get("timezone")).toBe("auto");
    expect(u.searchParams.get("current")).toContain("weather_code");
  });
});

describe("placeLabel", () => {
  it("ciudad, región y país sin repetir", () => {
    expect(placeLabel({ name: "Bogotá", admin1: "Bogotá D.C.", country: "Colombia" })).toBe("Bogotá D.C., Colombia");
    expect(placeLabel({ name: "Madrid", admin1: "Madrid", country: "España" })).toBe("España");
    expect(placeLabel({ name: "X" })).toBe("");
  });
});

describe("parseForecast", () => {
  const raw = {
    current: { time: "2026-12-13T16:15", temperature_2m: 18.4, apparent_temperature: 17.2, weather_code: 3, is_day: 1, relative_humidity_2m: 70, wind_speed_10m: 9.6 },
    hourly: {
      time: ["2026-12-13T15:00", "2026-12-13T16:00", "2026-12-13T17:00", "2026-12-13T18:00"],
      temperature_2m: [18, 18.4, 17.6, 16],
      weather_code: [3, 3, 61, 61],
      precipitation_probability: [10, 20, 60, 70],
      is_day: [1, 1, 1, 0],
    },
    daily: {
      time: ["2026-12-13", "2026-12-14"],
      weather_code: [61, 0],
      temperature_2m_max: [20.2, 22.8],
      temperature_2m_min: [9.6, 8.1],
      precipitation_probability_max: [70, 5],
      sunrise: ["2026-12-13T05:52", "2026-12-14T05:53"],
      sunset: ["2026-12-13T17:47", "2026-12-14T17:47"],
    },
  };

  it("redondea y desde la hora actual del lugar", () => {
    const f = parseForecast(raw);
    expect(f.now).toEqual({ temp: 18, feels: 17, code: 3, day: true, humidity: 70, wind: 10 });
    expect(f.hours.map((h) => h.time)).toEqual(["16:00", "17:00", "18:00"]);
    expect(f.hours[1]).toEqual({ time: "17:00", temp: 18, code: 61, rain: 60, day: true });
    expect(f.days[0]).toEqual({ date: "2026-12-13", code: 61, max: 20, min: 10, rain: 70, sunrise: "05:52", sunset: "17:47" });
  });
});

describe("isStale", () => {
  it("más de 30 minutos, o nunca", () => {
    expect(isStale(null, 0)).toBe(true);
    expect(isStale(1000, 1000 + WEATHER_STALE_MS - 1)).toBe(false);
    expect(isStale(1000, 1000 + WEATHER_STALE_MS)).toBe(true);
  });
});
