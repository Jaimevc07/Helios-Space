import { api } from "../../lib/api";
import { weatherKind } from "../../lib/weather";
import { useWeather, WeatherGlyph } from "../useWeather";
import { WidgetFrame } from "./WidgetFrame";

const open = () => api.openPanel("weather").catch(() => {});

/**
 * Weather of the chosen city: icon, temperature, what it's like, today's high / low and chance of rain. Click it
 * for the forecast by hours and days (and to change the city). Until a city is chosen it asks for one.
 */
export function WeatherWidget() {
  const { place, data, error } = useWeather();
  const today = data?.forecast.days[0];
  const now = data?.forecast.now;

  return (
    <WidgetFrame className="ww">
      <button className="ww-body" onClick={open} title={place ? "Ver pronóstico" : "Elegir ciudad"}>
        {!place ? (
          <span className="ww-empty">
            <WeatherGlyph code={2} size={38} />
            <b>Tiempo</b>
            <small>Elige tu ciudad</small>
          </span>
        ) : !now || !today ? (
          <span className="ww-empty">
            <b>{place.name}</b>
            <small>{error ?? "Cargando…"}</small>
          </span>
        ) : (
          <>
            <span className="ww-city" title={error ?? undefined}>
              {place.name}
              {error && <i className="ww-stale" />}
            </span>
            <span className="ww-main">
              <WeatherGlyph code={now.code} day={now.day} size={40} />
              <b className="ww-temp">{now.temp}°</b>
            </span>
            <span className="ww-label">{weatherKind(now.code).label}</span>
            <span className="ww-range">
              ↑{today.max}° ↓{today.min}°{today.rain > 0 && <em> · {today.rain}% lluvia</em>}
            </span>
          </>
        )}
      </button>
    </WidgetFrame>
  );
}
