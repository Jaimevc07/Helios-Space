import { useEffect, useState } from "react";
import { placeLabel, searchUrl, weatherKind, type Place } from "../lib/weather";
import { PanelCard } from "./Panel";
import { updatedText, useWeather, WeatherGlyph } from "./useWeather";

const DAY_NAMES = ["Dom", "Lun", "Mar", "Mié", "Jue", "Vie", "Sáb"];
const dayName = (ymd: string, i: number) => (i === 0 ? "Hoy" : i === 1 ? "Mañana" : DAY_NAMES[new Date(`${ymd}T12:00`).getDay()]);

/** Weather panel: now, the next hours, the next days; "Cambiar" (or no city yet) shows the city search. */
export function WeatherPanel() {
  const { place, setPlace, data, error, loading, refresh } = useWeather();
  const [searching, setSearching] = useState(!place);
  const f = data?.forecast;

  return (
    <PanelCard
      className="pn-weather"
      icon={<WeatherGlyph code={f?.now.code ?? 2} day={f?.now.day ?? true} size={18} />}
      title={place && !searching ? place.name : "Tiempo"}
      right={
        place && !searching ? (
          <button className="wn-link" onClick={() => setSearching(true)}>
            Cambiar ciudad
          </button>
        ) : null
      }
    >
      {searching || !place ? (
        <CitySearch
          onPick={(p) => {
            setPlace(p);
            setSearching(false);
          }}
          onCancel={place ? () => setSearching(false) : undefined}
        />
      ) : !f ? (
        <p className="pn-empty">{error ?? "Cargando…"}</p>
      ) : (
        <div className="wp">
          <div className="wp-now">
            <WeatherGlyph code={f.now.code} day={f.now.day} size={76} />
            <div className="wp-now-text">
              <b>{f.now.temp}°</b>
              <span>{weatherKind(f.now.code).label}</span>
              <small>
                Sensación {f.now.feels}° · Humedad {f.now.humidity}% · Viento {f.now.wind} km/h
              </small>
            </div>
          </div>
          <div className="wp-hours">
            {f.hours.slice(0, 12).map((h, i) => (
              <div key={h.time + i} className="wp-hour">
                <small>{i === 0 ? "Ahora" : h.time.replace(/^0/, "")}</small>
                <WeatherGlyph code={h.code} day={h.day} size={24} />
                <b>{h.temp}°</b>
                <em className={h.rain >= 30 ? "" : "dim"}>{h.rain}%</em>
              </div>
            ))}
          </div>
          <ul className="wp-days">
            {f.days.map((d, i) => (
              <li key={d.date}>
                <span className="wp-day">{dayName(d.date, i)}</span>
                <WeatherGlyph code={d.code} size={22} />
                <em className={d.rain >= 30 ? "" : "dim"}>{d.rain}%</em>
                <span className="wp-min">{d.min}°</span>
                <span className="wp-max">{d.max}°</span>
              </li>
            ))}
          </ul>
          <div className="wp-foot">
            <span>
              Amanece {f.days[0].sunrise} · Anochece {f.days[0].sunset}
            </span>
            <button className="wn-link" disabled={loading} onClick={() => refresh(true)} title={error ?? undefined}>
              {loading ? "Actualizando…" : error ? `${error} · Reintentar` : updatedText(data!.at, Date.now())}
            </button>
          </div>
        </div>
      )}
    </PanelCard>
  );
}

interface Result {
  id: number;
  name: string;
  latitude: number;
  longitude: number;
  admin1?: string;
  country?: string;
}

/** Type a city, pick it from Open-Meteo's matches. */
function CitySearch({ onPick, onCancel }: { onPick: (p: Place) => void; onCancel?: () => void }) {
  const [q, setQ] = useState("");
  const [results, setResults] = useState<Result[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Search as you type, a moment after the last key.
  useEffect(() => {
    if (q.trim().length < 2) {
      setResults(null);
      return;
    }
    let live = true;
    const id = setTimeout(() => {
      fetch(searchUrl(q))
        .then((r) => (r.ok ? r.json() : Promise.reject()))
        .then((j) => live && (setResults(j.results ?? []), setError(null)))
        .catch(() => live && setError(navigator.onLine ? "No se pudo buscar" : "Sin conexión"));
    }, 300);
    return () => {
      live = false;
      clearTimeout(id);
    };
  }, [q]);

  return (
    <div className="wp-search">
      <span className="pn-label">¿De qué ciudad quieres el tiempo?</span>
      <form className="wn-add" onSubmit={(e) => (e.preventDefault(), results?.[0] && pick(results[0]))}>
        <input autoFocus value={q} onChange={(e) => setQ(e.target.value)} placeholder="Escribe tu ciudad…" spellCheck={false} />
      </form>
      <ul className="wn-list pn-pick">
        {results?.map((r) => (
          <li key={r.id}>
            <button className="pn-row-text wp-result" onClick={() => pick(r)}>
              <span className="wn-text">{r.name}</span>
              <small>{placeLabel(r)}</small>
            </button>
          </li>
        ))}
        {results?.length === 0 && <li className="wn-empty">No encontré esa ciudad</li>}
        {error && <li className="wn-empty">{error}</li>}
      </ul>
      {onCancel && (
        <button className="pn-btn" onClick={onCancel}>
          Cancelar
        </button>
      )}
    </div>
  );

  function pick(r: Result) {
    onPick({ name: r.name, lat: r.latitude, lon: r.longitude, region: placeLabel(r) || undefined });
  }
}
