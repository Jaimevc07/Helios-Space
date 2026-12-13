import { useCallback, useEffect, useRef, useState } from "react";
import { forecastUrl, isStale, parseForecast, weatherKind, type Place, type WeatherCache, type WeatherIcon } from "../lib/weather";
import { useStored } from "./widgets/useStored";

const PLACE_KEY = "helios.weather.place";
const CACHE_KEY = "helios.weather";
/** How often to look whether the forecast is due (it is fetched only when older than 30 min). */
const CHECK_MS = 5 * 60_000;

const samePlace = (a: Place, b: Place) => a.lat === b.lat && a.lon === b.lon;

/**
 * The chosen city and its forecast, shared by every window (localStorage). Fetched when older than 30 minutes,
 * when the city changes and when the connection comes back; offline, the last forecast stays.
 */
export function useWeather() {
  const [place, setPlace] = useStored<Place | null>(PLACE_KEY, null);
  const [cache, setCache] = useStored<WeatherCache | null>(CACHE_KEY, null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const busy = useRef(false);

  const current = place && cache && samePlace(cache.place, place) ? cache : null;

  const refresh = useCallback(
    async (force = false) => {
      if (!place || busy.current) return;
      if (!force && current && !isStale(current.at, Date.now())) return;
      busy.current = true;
      setLoading(true);
      try {
        const res = await fetch(forecastUrl(place));
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        setCache({ place, forecast: parseForecast(await res.json()), at: Date.now() });
        setError(null);
      } catch {
        setError(navigator.onLine ? "No se pudo actualizar" : "Sin conexión");
      } finally {
        busy.current = false;
        setLoading(false);
      }
    },
    [place, current, setCache],
  );

  const refreshRef = useRef(refresh);
  refreshRef.current = refresh;
  useEffect(() => {
    refreshRef.current();
  }, [place?.lat, place?.lon]);
  useEffect(() => {
    const check = () => refreshRef.current();
    const id = setInterval(check, CHECK_MS);
    window.addEventListener("online", check);
    return () => {
      clearInterval(id);
      window.removeEventListener("online", check);
    };
  }, []);

  return { place, setPlace, data: current, error, loading, refresh };
}

/** "Actualizado hace 5 min". */
export function updatedText(at: number, now: number): string {
  const min = Math.floor((now - at) / 60_000);
  if (min < 1) return "Actualizado ahora";
  if (min < 60) return `Actualizado hace ${min} min`;
  const h = Math.floor(min / 60);
  return `Actualizado hace ${h} h`;
}

const SUN = "#ffc94d";
const CLOUD = "#dfe3ec";
const DROP = "#6f9bff";

function Sun({ cx = 12, cy = 12, r = 4.2 }: { cx?: number; cy?: number; r?: number }) {
  const rays = Array.from({ length: 8 }, (_, i) => {
    const a = (i * Math.PI) / 4;
    return <path key={i} d={`M${cx + Math.cos(a) * (r + 2)} ${cy + Math.sin(a) * (r + 2)}L${cx + Math.cos(a) * (r + 3.8)} ${cy + Math.sin(a) * (r + 3.8)}`} />;
  });
  return (
    <g stroke={SUN} strokeWidth="1.8" strokeLinecap="round">
      <circle cx={cx} cy={cy} r={r} fill={SUN} stroke="none" />
      {rays}
    </g>
  );
}

const Moon = ({ x = 0, y = 0 }: { x?: number; y?: number }) => (
  <path transform={`translate(${x} ${y})`} d="M15.5 4.5a7.5 7.5 0 1 0 4 13.6A8.5 8.5 0 0 1 15.5 4.5z" fill="#c9d4ff" />
);

const Cloud = ({ fill = CLOUD, y = 0 }: { fill?: string; y?: number }) => (
  <path transform={`translate(0 ${y})`} d="M7 19.5h10.5a4 4 0 0 0 .4-8 5.5 5.5 0 0 0-10.6 1.2A3.4 3.4 0 0 0 7 19.5z" fill={fill} />
);

/** Weather icon in colour (sun, moon at night, clouds, rain, snow, storm). */
export function WeatherGlyph({ code, day = true, size = 24 }: { code: number; day?: boolean; size?: number }) {
  const icon: WeatherIcon = weatherKind(code).icon;
  return (
    <svg className="weather-glyph" viewBox="0 0 24 24" width={size} height={size} aria-label={weatherKind(code).label} role="img">
      {icon === "clear" && (day ? <Sun /> : <Moon x={-2} />)}
      {icon === "partly" && (
        <>
          {day ? <Sun cx={9} cy={9} r={3.4} /> : <g transform="translate(-5 -3) scale(.8)"><Moon /></g>}
          <Cloud y={1.5} />
        </>
      )}
      {(icon === "cloudy" || icon === "fog") && (
        <>
          <g opacity=".55" transform="translate(-3 -4) scale(.8)">
            <Cloud />
          </g>
          <Cloud y={icon === "fog" ? -3 : 0} />
          {icon === "fog" && (
            <g stroke={CLOUD} strokeWidth="1.6" strokeLinecap="round" opacity=".8">
              <path d="M5 19h14M7 22h10" />
            </g>
          )}
        </>
      )}
      {(icon === "drizzle" || icon === "rain" || icon === "storm" || icon === "snow") && (
        <>
          <Cloud y={-4} fill={icon === "storm" ? "#aab1c0" : CLOUD} />
          {icon === "rain" && (
            <g stroke={DROP} strokeWidth="1.9" strokeLinecap="round">
              <path d="M8.5 18l-1 3M12.5 18l-1 3M16.5 18l-1 3" />
            </g>
          )}
          {icon === "drizzle" && (
            <g fill={DROP}>
              <circle cx="8.5" cy="19.5" r="1" />
              <circle cx="12.5" cy="20.5" r="1" />
              <circle cx="16.5" cy="19.5" r="1" />
            </g>
          )}
          {icon === "snow" && (
            <g fill="#fff">
              <circle cx="8.5" cy="19" r="1.2" />
              <circle cx="12.5" cy="21" r="1.2" />
              <circle cx="16.5" cy="19" r="1.2" />
            </g>
          )}
          {icon === "storm" && <path d="M12.8 15.5l-3 4.5h2.6l-1.2 3.5 4-5h-2.7l1.6-3z" fill={SUN} />}
        </>
      )}
    </svg>
  );
}
