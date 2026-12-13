/**
 * Weather from Open-Meteo (free, no account or key): city search and forecast. Only the chosen city's coordinates
 * are sent. Pure helpers here; fetching and caching live in src/shell/useWeather.ts.
 */

export interface Place {
  name: string;
  lat: number;
  lon: number;
  /** "Cundinamarca, Colombia" — to tell cities with the same name apart. */
  region?: string;
}

export type WeatherIcon = "clear" | "partly" | "cloudy" | "fog" | "drizzle" | "rain" | "snow" | "storm";

export interface Forecast {
  now: { temp: number; feels: number; code: number; day: boolean; humidity: number; wind: number };
  /** From the current hour on (local time of the place). */
  hours: { time: string; temp: number; code: number; rain: number; day: boolean }[];
  days: { date: string; code: number; max: number; min: number; rain: number; sunrise: string; sunset: string }[];
}

/** Last forecast and when it was fetched (ms). */
export interface WeatherCache {
  place: Place;
  forecast: Forecast;
  at: number;
}

export const WEATHER_STALE_MS = 30 * 60_000;

export function isStale(at: number | null, now: number): boolean {
  return at === null || now - at >= WEATHER_STALE_MS;
}

/** WMO weather code → icon and Spanish name. */
export function weatherKind(code: number): { icon: WeatherIcon; label: string } {
  if (code === 0) return { icon: "clear", label: "Despejado" };
  if (code === 1) return { icon: "partly", label: "Casi despejado" };
  if (code === 2) return { icon: "partly", label: "Parcialmente nublado" };
  if (code === 3) return { icon: "cloudy", label: "Nublado" };
  if (code === 45 || code === 48) return { icon: "fog", label: "Niebla" };
  if (code >= 51 && code <= 57) return { icon: "drizzle", label: "Llovizna" };
  if ((code >= 61 && code <= 67) || (code >= 80 && code <= 82)) return { icon: "rain", label: code >= 65 && code <= 67 ? "Lluvia fuerte" : code >= 80 ? "Chubascos" : "Lluvia" };
  if ((code >= 71 && code <= 77) || code === 85 || code === 86) return { icon: "snow", label: "Nieve" };
  if (code >= 95 && code <= 99) return { icon: "storm", label: "Tormenta" };
  return { icon: "cloudy", label: "Nublado" };
}

export function searchUrl(query: string): string {
  return `https://geocoding-api.open-meteo.com/v1/search?name=${encodeURIComponent(query.trim())}&count=6&language=es&format=json`;
}

export function forecastUrl(p: Place): string {
  const q = new URLSearchParams({
    latitude: String(p.lat),
    longitude: String(p.lon),
    current: "temperature_2m,apparent_temperature,weather_code,is_day,relative_humidity_2m,wind_speed_10m",
    hourly: "temperature_2m,weather_code,precipitation_probability,is_day",
    daily: "weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,sunrise,sunset",
    timezone: "auto",
    forecast_days: "6",
  });
  return `https://api.open-meteo.com/v1/forecast?${q}`;
}

/** Region and country of a search result, without repeating the city name. */
export function placeLabel(r: { name: string; admin1?: string; country?: string }): string {
  return [r.admin1, r.country].filter((x): x is string => !!x && x !== r.name).join(", ");
}

/* eslint-disable @typescript-eslint/no-explicit-any */
/** Open-Meteo's answer → what the widget and the panel show (rounded; hours from the current one). */
export function parseForecast(raw: any): Forecast {
  const c = raw.current;
  const h = raw.hourly;
  const d = raw.daily;
  const hourNow = String(c.time).slice(0, 13); // "2026-12-13T16"
  const start = Math.max(0, (h.time as string[]).findIndex((t) => t.slice(0, 13) === hourNow));
  const hours = (h.time as string[]).slice(start, start + 24).map((t, j) => {
    const i = start + j;
    return { time: t.slice(11, 16), temp: Math.round(h.temperature_2m[i]), code: h.weather_code[i], rain: h.precipitation_probability[i] ?? 0, day: h.is_day[i] === 1 };
  });
  const days = (d.time as string[]).map((date, i) => ({
    date,
    code: d.weather_code[i],
    max: Math.round(d.temperature_2m_max[i]),
    min: Math.round(d.temperature_2m_min[i]),
    rain: d.precipitation_probability_max[i] ?? 0,
    sunrise: String(d.sunrise[i]).slice(11, 16),
    sunset: String(d.sunset[i]).slice(11, 16),
  }));
  return {
    now: {
      temp: Math.round(c.temperature_2m),
      feels: Math.round(c.apparent_temperature),
      code: c.weather_code,
      day: c.is_day === 1,
      humidity: Math.round(c.relative_humidity_2m),
      wind: Math.round(c.wind_speed_10m),
    },
    hours,
    days,
  };
}
