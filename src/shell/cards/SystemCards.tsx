import { useEffect, useState, type CSSProperties, type ReactNode } from "react";
import { checkForUpdate, installUpdate, useCurrentVersion, useUpdate } from "../../lib/updater";
import { api, type AudioOutput, type PowerAction, type PowerMode, type SystemStatus } from "../../lib/api";
import { batteryState, batteryText, monthGrid, sameDay } from "../../lib/topbar";
import { BatteryIcon, SpeakerIcon } from "../StatusIcons";
import { Card, ErrorLine, Spinner, errorText, usePoll } from "./common";
import { parseYmd, shortTime, todosOn, updateTodo, ymd } from "../../lib/planner";
import { addTodo } from "../../lib/widgets";
import { TimeField, TodoCheck } from "../PlannerParts";
import { newId, useTodos } from "../usePlanner";

// ───────────── Sound ─────────────

const OutputIcon = ({ o }: { o: AudioOutput }) => {
  const n = `${o.name} ${o.device}`.toLowerCase();
  const headphones = o.bluetooth || /auric|headphone|headset|buds|pods/.test(n);
  return (
    <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
      {headphones ? (
        <path d="M4 13a8 8 0 0 1 16 0v4a2 2 0 0 1-2 2h-1v-6h3M4 13v4a2 2 0 0 0 2 2h1v-6H4" />
      ) : /hdmi|display|monitor|tv/.test(n) ? (
        <path d="M3 5h18v11H3zM8 20h8" />
      ) : (
        <path d="M7 3h10a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM12 17a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM12 7h.01" />
      )}
    </svg>
  );
};

/** Volume, mute and which output plays the sound — chosen right here. */
export function SoundCard() {
  const [status, refresh] = usePoll(api.systemStatus, null as SystemStatus | null);
  const [outputs, refreshOutputs] = usePoll(api.audioOutputs, [] as AudioOutput[], 3000);
  const [level, setLevel] = useState<number | null>(null); // while dragging
  const [switching, setSwitching] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const vol = status?.volume;
  const shown = level ?? vol?.level ?? 0;
  const current = outputs.find((o) => o.default);

  const set = (v: number) => {
    setLevel(v);
    api.setVolume({ level: v, muted: v > 0 ? false : undefined }).finally(refresh);
  };
  const choose = (o: AudioOutput) => {
    if (o.default || switching) return;
    setError(null);
    setSwitching(o.id);
    api
      .setAudioOutput(o.id)
      .catch((e) => setError(errorText(e)))
      .finally(() => (setSwitching(null), refreshOutputs(), refresh()));
  };

  return (
    <Card
      icon={<SpeakerIcon level={shown} muted={!!vol?.muted} />}
      title="Sonido"
      sub={current ? `${current.name} · ${current.device}` : "Sin salida de audio"}
      settings={["Configuración de sonido", "ms-settings:sound"]}
    >
      {vol && (
        <div className="qc-slider">
          <button className="qc-mute" onClick={() => api.setVolume({ muted: !vol.muted }).finally(refresh)} title={vol.muted ? "Activar sonido" : "Silenciar"}>
            <SpeakerIcon level={shown} muted={vol.muted} />
          </button>
          <input
            type="range"
            min={0}
            max={100}
            value={vol.muted ? 0 : shown}
            onChange={(e) => set(Number(e.target.value))}
            onPointerUp={() => setLevel(null)}
            style={{ "--p": `${vol.muted ? 0 : shown}%` } as CSSProperties}
          />
          <span className="qc-pct">{vol.muted ? "0" : shown}%</span>
        </div>
      )}
      {outputs.length > 1 && (
        <>
          <div className="qc-label">Salida</div>
          <ul className="qc-list">
            {outputs.map((o) => (
              <li key={o.id}>
                <button className={`qc-row ${o.default ? "active" : ""}`} onClick={() => choose(o)} disabled={!!switching}>
                  <OutputIcon o={o} />
                  <span className="qc-name">
                    {o.device || o.name}
                    <small className="qc-hint">{o.name}</small>
                  </span>
                  <span className="qc-state">{switching === o.id ? <Spinner /> : o.default ? "✓" : ""}</span>
                </button>
              </li>
            ))}
          </ul>
        </>
      )}
      <ErrorLine text={error} />
    </Card>
  );
}

// ───────────── Battery & power mode ─────────────

const MODES: { mode: PowerMode; label: string }[] = [
  { mode: "efficiency", label: "Eficiencia" },
  { mode: "balanced", label: "Equilibrado" },
  { mode: "performance", label: "Rendimiento" },
];

/** Battery level and state, Windows' power mode (chosen here) and the battery's health. */
export function BatteryCard() {
  const [status] = usePoll(api.systemStatus, null as SystemStatus | null);
  const [mode, refreshMode] = usePoll(api.powerMode, null as PowerMode | null, 5000);
  const [health] = usePoll(api.batteryHealth, null as Awaited<ReturnType<typeof api.batteryHealth>>, 60_000);
  const [setting, setSetting] = useState<PowerMode | null>(null);
  const [error, setError] = useState<string | null>(null);
  const bat = status?.battery;

  const choose = (m: PowerMode) => {
    setError(null);
    setSetting(m);
    api
      .setPowerMode(m)
      .catch((e) => setError(errorText(e)))
      .finally(() => (refreshMode(), setSetting(null)));
  };

  const modes = mode !== null && (
    <div className="qc-segment" role="radiogroup" aria-label="Modo de energía">
      {MODES.map(({ mode: m, label }) => (
        <button key={m} role="radio" aria-checked={(setting ?? mode) === m} className={(setting ?? mode) === m ? "on" : ""} onClick={() => choose(m)} disabled={!!setting}>
          {label}
        </button>
      ))}
    </div>
  );

  if (!bat) {
    return (
      <Card icon={<span />} title="Energía" sub="Sin batería" settings={["Opciones de energía", "ms-settings:powersleep"]}>
        {modes}
        <ErrorLine text={error} />
      </Card>
    );
  }
  const state = batteryState(bat);
  return (
    <Card icon={<BatteryIcon battery={bat} />} title="Batería" sub={batteryText(bat)} settings={["Ahorro de energía", "ms-settings:batterysaver"]}>
      <div className="qc-battery">
        <span className="qc-big">{bat.percent}%</span>
        <div className="qc-bar">
          <span style={{ width: `${bat.percent}%` }} className={state} />
        </div>
      </div>
      <div className="qc-label">Modo de energía</div>
      {modes}
      <ErrorLine text={error} />
      <div className="qc-line">
        <span>Ahorro de energía</span>
        <b className={bat.saver ? "on" : ""}>{bat.saver ? "Activado" : "Desactivado"}</b>
      </div>
      {health && (
        <div className="qc-line" title={`${Math.round(health.fullMwh / 1000)} de ${Math.round(health.designMwh / 1000)} Wh de fábrica`}>
          <span>Salud de la batería</span>
          <b className={health.percent >= 80 ? "on" : "warn"}>{health.percent}%</b>
        </div>
      )}
    </Card>
  );
}

// ───────────── Calendar ─────────────

const WEEKDAYS = ["L", "M", "X", "J", "V", "S", "D"];
const monthFmt = new Intl.DateTimeFormat("es-CO", { month: "long", year: "numeric" });
const longFmt = new Intl.DateTimeFormat("es-CO", { weekday: "long", day: "numeric", month: "long", year: "numeric" });
const timeFmt = new Intl.DateTimeFormat("es-CO", { hour: "numeric", minute: "2-digit", second: "2-digit" });
const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

const dayFmt = new Intl.DateTimeFormat("es-CO", { weekday: "long", day: "numeric", month: "long" });

/**
 * The month, Monday first, today highlighted; ‹ › change month, "Hoy" comes back. Days with pending tasks have a
 * dot; clicking a day shows its tasks below, where new ones can be added (with an optional reminder time).
 */
export function CalendarCard() {
  const [now, setNow] = useState(() => new Date());
  const [shown, setShown] = useState(() => ({ y: now.getFullYear(), m: now.getMonth() }));
  const [dir, setDir] = useState<"prev" | "next" | null>(null);
  useEffect(() => {
    const id = setInterval(() => setNow(new Date()), 1000);
    return () => clearInterval(id);
  }, []);
  const go = (delta: number) => {
    setDir(delta < 0 ? "prev" : "next");
    setShown(({ y, m }) => {
      const d = new Date(y, m + delta, 1);
      return { y: d.getFullYear(), m: d.getMonth() };
    });
  };
  const isCurrent = shown.y === now.getFullYear() && shown.m === now.getMonth();
  const weeks = monthGrid(shown.y, shown.m);
  const [todos, setTodos] = useTodos();
  const [day, setDay] = useState(() => ymd(new Date()));
  const [text, setText] = useState("");
  const [time, setTime] = useState<string | undefined>(undefined);
  const marked = new Set(todos.filter((t) => t.date && !t.done).map((t) => t.date!));
  const dayTodos = todosOn(todos, day);
  const isToday = day === ymd(now);
  const open = (id?: string) => api.closeFlyout().then(() => api.openPanel("tasks", id));

  return (
    <div className="qc cal">
      <header className="cal-head">
        <span className="cal-time">{timeFmt.format(now)}</span>
        <span className="cal-date">{cap(longFmt.format(now))}</span>
      </header>
      <div className="cal-nav">
        <b>{cap(monthFmt.format(new Date(shown.y, shown.m, 1)))}</b>
        {!isCurrent && (
          <button className="qc-link" onClick={() => (setDir(null), setShown({ y: now.getFullYear(), m: now.getMonth() }))}>
            Hoy
          </button>
        )}
        <button className="cal-arrow" title="Mes anterior" onClick={() => go(-1)}>
          ‹
        </button>
        <button className="cal-arrow" title="Mes siguiente" onClick={() => go(1)}>
          ›
        </button>
      </div>
      <div className={`cal-grid ${dir ?? ""}`} key={`${shown.y}-${shown.m}`} onWheel={(e) => go(e.deltaY > 0 ? 1 : -1)}>
        {WEEKDAYS.map((d) => (
          <span key={d} className="cal-wd">
            {d}
          </span>
        ))}
        {weeks.flat().map((d) => {
          const key = ymd(d);
          return (
            <button
              key={key}
              className={`cal-day ${d.getMonth() !== shown.m ? "out" : ""} ${sameDay(d, now) ? "today" : ""} ${d.getDay() === 0 || d.getDay() === 6 ? "weekend" : ""} ${key === day ? "sel" : ""} ${marked.has(key) ? "dot" : ""}`}
              onClick={() => setDay(key)}
            >
              {d.getDate()}
            </button>
          );
        })}
      </div>
      <div className="cal-tasks">
        <div className="cal-tasks-head">
          <b>{isToday ? "Hoy" : cap(dayFmt.format(parseYmd(day)))}</b>
          <button className="qc-link" onClick={() => open()}>
            Todas las tareas
          </button>
        </div>
        {dayTodos.length > 0 && (
          <ul className="wn-list cal-list">
            {dayTodos.map((t) => (
              <li key={t.id} className={t.done ? "done" : ""}>
                <TodoCheck done={t.done} onToggle={() => setTodos((l) => updateTodo(l, t.id, { done: !t.done }))} />
                <button className="wn-text" title="Abrir" onClick={() => open(t.id)}>
                  {t.text}
                </button>
                {t.time && <small className="pl-when alarm">{shortTime(t.time)}</small>}
              </li>
            ))}
          </ul>
        )}
        <form
          className="cal-add"
          onSubmit={(e) => {
            e.preventDefault();
            setTodos((l) => addTodo(l, text, newId(), { date: day, time }));
            setText("");
            setTime(undefined);
          }}
        >
          <input value={text} onChange={(e) => setText(e.target.value)} placeholder={dayTodos.length ? "Otra tarea para este día…" : "Tarea para este día…"} maxLength={500} spellCheck={false} />
          <TimeField value={time} onChange={setTime} />
        </form>
      </div>
    </div>
  );
}

// ───────────── Power ─────────────

const POWER: { action: PowerAction | "quit"; label: string; confirm?: string; icon: string }[] = [
  { action: "sleep", label: "Suspender", icon: "M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z" },
  { action: "lock", label: "Bloquear", icon: "M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3" },
  { action: "signout", label: "Cerrar sesión", confirm: "Cerrando sesión", icon: "M10 5H5v14h5M14 8l4 4-4 4M18 12H9" },
  { action: "restart", label: "Reiniciar", confirm: "Reiniciando", icon: "M4 12a8 8 0 1 0 2.5-5.8M4 4v4h4" },
  { action: "shutdown", label: "Apagar", confirm: "Apagando", icon: "M12 3v8M6.3 6.8a8 8 0 1 0 11.4 0" },
  { action: "quit", label: "Salir de Helios", icon: "M14 4h5v16h-5M10 8l-4 4 4 4M6 12h10" },
];

const COUNTDOWN = 5;

/** Helios' version and its update: checked when the card opens, installed with one click. */
function UpdateRow() {
  const update = useUpdate();
  const version = useCurrentVersion();
  useEffect(() => {
    if (update.phase === "idle") void checkForUpdate();
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  let text: string;
  let action: ReactNode = null;
  switch (update.phase) {
    case "available":
      text = `Nueva versión ${update.version}`;
      action = (
        <button className="qc-mini head" onClick={() => void installUpdate()}>
          Actualizar
        </button>
      );
      break;
    case "downloading": {
      const pct = update.total ? Math.round((update.done / update.total) * 100) : null;
      text = `Descargando ${update.version}${pct !== null ? ` · ${pct}%` : "…"}`;
      break;
    }
    case "ready":
      text = `Reiniciando con ${update.version}…`;
      break;
    case "checking":
      text = "Buscando actualizaciones…";
      break;
    case "latest":
      text = "Estás al día";
      break;
    case "error":
      text = update.message;
      action = (
        <button className="qc-mini head" onClick={() => void checkForUpdate()}>
          Reintentar
        </button>
      );
      break;
    default:
      text = "";
  }
  return (
    <div className="pw-update">
      <span>
        <b>Helios {version && `v${version}`}</b>
        {text && <small title={text}>{text}</small>}
      </span>
      {action}
    </div>
  );
}

/**
 * Power: sleep, lock, sign out, restart, shut down, leave Helios. Sign out / restart / shut down count down 5 s
 * first (cancel, or do it now), warning when apps are open. Closing the card cancels the countdown.
 */
export function PowerCard() {
  const [pending, setPending] = useState<(typeof POWER)[number] | null>(null);
  const [left, setLeft] = useState(COUNTDOWN);
  const [apps, setApps] = useState(0);
  const [error, setError] = useState<string | null>(null);

  const run = (action: PowerAction | "quit") => {
    setError(null);
    if (action === "quit") return void api.quit();
    api.closeFlyout().finally(() => api.powerAction(action).catch((e) => setError(errorText(e))));
  };

  useEffect(() => {
    if (!pending) return;
    setLeft(COUNTDOWN);
    api.runningApps().then((r) => setApps(r.apps.length), () => setApps(0));
    const started = Date.now();
    const id = setInterval(() => {
      const l = COUNTDOWN - Math.floor((Date.now() - started) / 1000);
      setLeft(l);
      if (l <= 0) {
        clearInterval(id);
        run(pending.action);
      }
    }, 200);
    return () => clearInterval(id);
  }, [pending]); // eslint-disable-line react-hooks/exhaustive-deps

  if (pending) {
    return (
      <div className="qc power">
        <div className="pw-confirm">
          <svg viewBox="0 0 24 24" width="26" height="26" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
            <path d={pending.icon} />
          </svg>
          <b>
            {pending.confirm} en {Math.max(0, left)}…
          </b>
          {apps > 0 && (
            <small>
              Hay {apps} app{apps === 1 ? "" : "s"} abierta{apps === 1 ? "" : "s"}: guarda tu trabajo.
            </small>
          )}
          <div className="pw-progress">
            <span style={{ animationDuration: `${COUNTDOWN}s` }} />
          </div>
          <div className="qc-actions center">
            <button className="qc-btn" onClick={() => setPending(null)} autoFocus>
              Cancelar
            </button>
            <button className="qc-btn danger" onClick={() => (setPending(null), run(pending.action as PowerAction))}>
              {pending.label} ahora
            </button>
          </div>
        </div>
      </div>
    );
  }
  return (
    <div className="qc power">
      <div className="pw-grid">
        {POWER.map((p) => (
          <button key={p.action} className={`pw-btn ${p.action}`} onClick={() => (p.confirm ? setPending(p) : run(p.action))}>
            <span className="pw-icon">
              <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
                <path d={p.icon} />
              </svg>
            </span>
            {p.label}
          </button>
        ))}
      </div>
      <ErrorLine text={error} />
      <small className="pw-hint">Ctrl+Alt+Q también sale de Helios</small>
      <UpdateRow />
    </div>
  );
}
