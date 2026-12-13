import { useEffect, useMemo, useState, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, type PanelKind } from "../lib/api";
import { formatWhen, PHASE_NAMES, pomoFinish, pomoSetPhase, updateTodo, ymd, type PomoSettings } from "../lib/planner";
import { addTodo, clearDone, formatClock, removeTodo, timerAdd, timerLeft, timerPause, timerReset, timerStart, type PomoPhase, type TimerState } from "../lib/widgets";
import { DayPicker, TimeField, TodoCheck } from "./PlannerParts";
import { KEYS, newId, usePomoLog, usePomoSettings, useTimer, useTodos } from "./usePlanner";
import { useStored } from "./widgets/useStored";
import { WeatherPanel } from "./WeatherPanel";

/** Page of the "panel" window: a card centred on the screen with the tasks or the pomodoro. */
export function Panel() {
  const [shown, setShown] = useState<{ kind: PanelKind; arg: string | null } | null>(null);

  useEffect(() => {
    document.documentElement.classList.add("panel-page");
    const uns = [listen<{ kind: PanelKind; arg: string | null }>("panel-show", (e) => setShown(e.payload)), listen("panel-hide", () => setShown(null))];
    api.panelShown().then((s) => s && setShown(s), () => {});
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && api.closePanel();
    window.addEventListener("keydown", onKey);
    return () => {
      uns.forEach((u) => void u.then((f) => f()));
      window.removeEventListener("keydown", onKey);
    };
  }, []);

  if (!shown) return null;
  if (shown.kind === "weather") return <WeatherPanel />;
  return shown.kind === "tasks" ? <TasksPanel key={shown.arg ?? "all"} select={shown.arg} /> : <PomodoroPanel />;
}

export function PanelCard({ icon, title, right, className = "", children }: { icon: ReactNode; title: string; right?: ReactNode; className?: string; children: ReactNode }) {
  return (
    <section className={`pn ${className}`}>
      <header className="pn-head">
        <span className="pn-icon">{icon}</span>
        <b className="pn-title">{title}</b>
        {right}
        <button className="pn-close" title="Cerrar (Esc)" aria-label="Cerrar" onClick={() => api.closePanel()}>
          <svg viewBox="0 0 24 24" width="12" height="12" fill="none" stroke="currentColor" strokeWidth="2.6" strokeLinecap="round">
            <path d="M6 6l12 12M18 6L6 18" />
          </svg>
        </button>
      </header>
      {children}
    </section>
  );
}

const stroke = { viewBox: "0 0 24 24", width: 16, height: 16, fill: "none", stroke: "currentColor", strokeWidth: 2, strokeLinecap: "round" as const, strokeLinejoin: "round" as const };

// ───────────── Tasks ─────────────

function TasksPanel({ select }: { select: string | null }) {
  const [todos, setTodos] = useTodos();
  const [text, setText] = useState("");
  const [selId, setSelId] = useState<string | null>(() => select ?? todos.find((t) => !t.done)?.id ?? null);
  const now = Date.now();
  const sel = todos.find((t) => t.id === selId) ?? null;
  const pending = todos.filter((t) => !t.done);
  const done = todos.filter((t) => t.done);
  const marked = useMemo(() => new Set(todos.filter((t) => t.date && !t.done).map((t) => t.date!)), [todos]);

  const row = (t: (typeof todos)[number]) => (
    <li key={t.id} className={`${t.done ? "done" : ""} ${t.id === selId ? "sel" : ""}`}>
      <TodoCheck done={t.done} onToggle={() => setTodos((l) => updateTodo(l, t.id, { done: !t.done }))} />
      <button className="pn-row-text" onClick={() => setSelId(t.id)}>
        <span className="wn-text">{t.text}</span>
        {t.date && <small className={`pl-when ${t.time ? "alarm" : ""}`}>{formatWhen(t, now)}</small>}
      </button>
    </li>
  );

  return (
    <PanelCard
      className="pn-tasks"
      icon={
        <svg {...stroke}>
          <circle cx="12" cy="12" r="9" />
          <path d="M8 12.5l2.7 2.7L16 9.8" />
        </svg>
      }
      title="Tareas"
      right={<span className="wn-meta">{pending.length ? `${pending.length} pendiente${pending.length === 1 ? "" : "s"}` : "Todo listo"}</span>}
    >
      <div className="pn-cols">
        <div className="pn-list-col">
          <form
            className="wn-add"
            onSubmit={(e) => {
              e.preventDefault();
              const id = newId();
              setTodos((l) => addTodo(l, text, id));
              if (text.trim()) setSelId(id);
              setText("");
            }}
          >
            <input autoFocus value={text} onChange={(e) => setText(e.target.value)} placeholder="Nueva tarea…" maxLength={500} spellCheck={false} />
          </form>
          <ul className="wn-list pn-list">
            {pending.map(row)}
            {done.length > 0 && (
              <li className="pn-sep">
                Hechas
                <button className="wn-link" onClick={() => setTodos(clearDone)}>
                  Limpiar
                </button>
              </li>
            )}
            {done.map(row)}
            {todos.length === 0 && <li className="wn-empty">Sin tareas</li>}
          </ul>
        </div>
        <div className="pn-detail">
          {sel ? (
            <TaskDetail key={sel.id} todo={sel} onChange={(p) => setTodos((l) => updateTodo(l, sel.id, p))} marked={marked} onDelete={() => (setTodos((l) => removeTodo(l, sel.id)), setSelId(null))} />
          ) : (
            <p className="pn-empty">Elige una tarea para verla completa</p>
          )}
        </div>
      </div>
    </PanelCard>
  );
}

function TaskDetail({
  todo,
  onChange,
  onDelete,
  marked,
}: {
  todo: { text: string; done: boolean; date?: string; time?: string };
  onChange: (p: Parameters<typeof updateTodo>[2]) => void;
  onDelete: () => void;
  marked: Set<string>;
}) {
  const [text, setText] = useState(todo.text);
  const today = ymd(new Date());
  const tomorrow = ymd(new Date(Date.now() + 86_400_000));
  const saveText = () => text.trim() && text.trim() !== todo.text && onChange({ text: text.trim() });

  return (
    <>
      <textarea
        className="pn-text"
        value={text}
        onChange={(e) => setText(e.target.value)}
        onBlur={saveText}
        maxLength={500}
        spellCheck={false}
        placeholder="Texto de la tarea"
      />
      <div className="pn-field">
        <span className="pn-label">Fecha</span>
        <span className="pn-chips">
          <button className={`pn-chip ${!todo.date ? "on" : ""}`} onClick={() => onChange({ date: null })}>
            Sin fecha
          </button>
          <button className={`pn-chip ${todo.date === today ? "on" : ""}`} onClick={() => onChange({ date: today })}>
            Hoy
          </button>
          <button className={`pn-chip ${todo.date === tomorrow ? "on" : ""}`} onClick={() => onChange({ date: tomorrow })}>
            Mañana
          </button>
        </span>
      </div>
      <DayPicker value={todo.date} onPick={(d) => onChange({ date: d })} marked={marked} />
      <div className={`pn-field ${todo.date ? "" : "off"}`}>
        <span className="pn-label">Recordarme a las</span>
        {todo.date ? <TimeField value={todo.time} onChange={(t) => onChange({ time: t ?? null })} /> : <small className="pn-hint">Elige un día primero</small>}
        {todo.time && (
          <button className="wn-link" onClick={() => onChange({ time: null })}>
            Quitar
          </button>
        )}
      </div>
      <div className="pn-actions">
        <button className="pn-btn danger" onClick={onDelete}>
          Borrar
        </button>
        <button className="pn-btn primary" onClick={() => (saveText(), onChange({ done: !todo.done }))}>
          {todo.done ? "Marcar pendiente" : "Marcar hecha"}
        </button>
      </div>
    </>
  );
}

// ───────────── Pomodoro ─────────────

const RING = 196;
const RING_STROKE = 10;
const RR = (RING - RING_STROKE) / 2;
const RC = 2 * Math.PI * RR;
const icon = { viewBox: "0 0 24 24", width: 18, height: 18, fill: "none", stroke: "currentColor", strokeWidth: 2.4, strokeLinecap: "round" as const, strokeLinejoin: "round" as const };
const PHASES: PomoPhase[] = ["focus", "short", "long"];

function PomodoroPanel() {
  const [timer, setTimer] = useTimer();
  const [settings, setSettings] = usePomoSettings();
  const [log] = usePomoLog();
  const [todos] = useTodos();
  const [taskId, setTaskId] = useStored<string | null>(KEYS.pomoTask, null);
  const [view, setView] = useState<"main" | "settings" | "task">("main");
  const [now, setNow] = useState(() => Date.now());
  const running = timer.endsAt !== null;

  useEffect(() => {
    if (!running) return;
    const id = setInterval(() => setNow(Date.now()), 250);
    return () => clearInterval(id);
  }, [running]);

  const pomo = timer.mode === "pomodoro";
  const phase = timer.phase ?? "focus";
  const left = timerLeft(timer, now);
  const paused = !running && timer.left < timer.duration;
  const progress = timer.rang ? 1 : timer.duration ? left / timer.duration : 0;
  const act = (f: (t: TimerState, now: number) => TimerState) => {
    const n = Date.now();
    setNow(n);
    setTimer((t) => ({ ...f(t, n), rang: false }));
  };
  const skip = () =>
    act((t, n) => {
      const next = pomoFinish({ ...t, endsAt: n }, settings, n).next;
      return t.endsAt === null ? { ...next, endsAt: null } : next;
    });
  const every = Math.max(1, settings.every);
  const filled = phase === "long" ? every : (timer.streak ?? 0) % every;
  const task = todos.find((t) => t.id === taskId && !t.done) ?? null;

  const changeSettings = (p: Partial<PomoSettings>) => {
    const next = { ...settings, ...p };
    setSettings(next);
    // Not started yet: the current phase takes its new length.
    if (pomo && !running && timer.left === timer.duration) setTimer((t) => pomoSetPhase(t, t.phase ?? "focus", next));
  };

  const header = (
    <span className="pn-seg">
      <button className={pomo ? "on" : ""} onClick={() => !pomo && setTimer((t) => pomoSetPhase(t, "focus", settings))}>
        Pomodoro
      </button>
      <button className={!pomo ? "on" : ""} onClick={() => pomo && setTimer({ duration: 300, left: 300, endsAt: null, mode: "timer" })}>
        Temporizador
      </button>
    </span>
  );

  return (
    <PanelCard
      className={`pn-pomo ${pomo ? phase : "timer"} ${timer.rang ? "rang" : ""}`}
      icon={
        <svg {...stroke}>
          <circle cx="12" cy="13" r="8" />
          <path d="M12 9v4l2.5 2.5M9.5 2.5h5" />
        </svg>
      }
      title={pomo ? "Pomodoro" : "Temporizador"}
      right={header}
    >
      {view === "settings" ? (
        <div className="pn-settings">
          <Stepper label="Enfoque" unit="min" value={settings.focus} min={1} max={120} onChange={(v) => changeSettings({ focus: v })} />
          <Stepper label="Descanso corto" unit="min" value={settings.short} min={1} max={60} onChange={(v) => changeSettings({ short: v })} />
          <Stepper label="Descanso largo" unit="min" value={settings.long} min={1} max={90} onChange={(v) => changeSettings({ long: v })} />
          <Stepper label="Descanso largo cada" unit="enfoques" value={settings.every} min={2} max={10} onChange={(v) => changeSettings({ every: v })} />
          <button className="pn-btn primary" onClick={() => setView("main")}>
            Listo
          </button>
        </div>
      ) : view === "task" ? (
        <div className="pn-settings">
          <span className="pn-label">¿En qué vas a trabajar?</span>
          <ul className="wn-list pn-pick">
            <li className={!taskId ? "sel" : ""}>
              <button className="pn-row-text" onClick={() => (setTaskId(null), setView("main"))}>
                <span className="wn-text">Ninguna</span>
              </button>
            </li>
            {todos
              .filter((t) => !t.done)
              .map((t) => (
                <li key={t.id} className={t.id === taskId ? "sel" : ""}>
                  <button className="pn-row-text" onClick={() => (setTaskId(t.id), setView("main"))}>
                    <span className="wn-text">{t.text}</span>
                  </button>
                </li>
              ))}
          </ul>
        </div>
      ) : (
        <div className="pn-pomo-main">
          {pomo && (
            <span className="pn-seg phases">
              {PHASES.map((p) => (
                <button key={p} className={p === phase ? "on" : ""} onClick={() => setTimer((t) => pomoSetPhase(t, p, settings))}>
                  {PHASE_NAMES[p]}
                </button>
              ))}
            </span>
          )}
          <div
            className="pn-ring"
            onWheel={(e) => !running && act((t, n) => timerAdd(t, e.deltaY < 0 ? 60 : -60, n))}
            title={running ? undefined : "Rueda: cambiar minutos"}
          >
            <svg viewBox={`0 0 ${RING} ${RING}`} width={RING} height={RING}>
              <circle className="wt-track" cx={RING / 2} cy={RING / 2} r={RR} strokeWidth={RING_STROKE} />
              <circle
                className="wt-arc"
                cx={RING / 2}
                cy={RING / 2}
                r={RR}
                strokeWidth={RING_STROKE}
                strokeDasharray={`${RC * progress} ${RC}`}
                transform={`rotate(-90 ${RING / 2} ${RING / 2})`}
              />
            </svg>
            <span className="pn-ring-in">
              <b>{timer.rang ? "¡Listo!" : formatClock(left)}</b>
              <small>{pomo ? PHASE_NAMES[phase] : running ? "En marcha" : paused ? "En pausa" : `${Math.round(timer.duration / 60)} min`}</small>
            </span>
          </div>
          <div className="pn-controls">
            <button className="wt-btn" title="Reiniciar" onClick={() => act((t) => timerReset(t))}>
              <svg {...icon}>
                <path d="M4 12a8 8 0 1 0 2.5-5.8M4 4v4h4" />
              </svg>
            </button>
            {running ? (
              <button className="wt-btn main" title="Pausar" onClick={() => act(timerPause)}>
                <svg {...icon} fill="currentColor" stroke="none">
                  <rect x="6.5" y="5" width="4" height="14" rx="1" />
                  <rect x="13.5" y="5" width="4" height="14" rx="1" />
                </svg>
              </button>
            ) : (
              <button className="wt-btn main" title="Iniciar" onClick={() => act(timerStart)}>
                <svg {...icon} fill="currentColor" stroke="none">
                  <path d="M8 5.5v13a1 1 0 0 0 1.5.9l10-6.5a1 1 0 0 0 0-1.8l-10-6.5A1 1 0 0 0 8 5.5z" />
                </svg>
              </button>
            )}
            {pomo ? (
              <button className="wt-btn" title="Saltar a la siguiente fase" onClick={skip}>
                <svg {...icon}>
                  <path d="M6 5l9 7-9 7zM18 5v14" />
                </svg>
              </button>
            ) : (
              <button className="wt-btn" title="Un minuto más" onClick={() => act((t, n) => timerAdd(t, 60, n))}>
                <span className="wt-plus1">+1</span>
              </button>
            )}
          </div>
          {pomo && (
            <>
              <div className="pn-dots" title={`Descanso largo cada ${every} enfoques`}>
                {Array.from({ length: every }, (_, i) => (
                  <span key={i} className={i < filled ? "on" : ""} />
                ))}
                <small>Hoy: {log[ymd(new Date())] ?? 0} pomodoros</small>
              </div>
              <div className="pn-foot">
                <button className="pn-task" onClick={() => setView("task")} title="Elegir la tarea en la que trabajas">
                  <span className="pn-label">Trabajando en</span>
                  <span className="wn-text">{task ? task.text : "Elegir tarea…"}</span>
                </button>
                <button className="pn-btn" onClick={() => setView("settings")}>
                  Ajustes
                </button>
              </div>
            </>
          )}
          {!pomo && <small className="pn-hint">Rueda sobre el aro: cambiar los minutos</small>}
        </div>
      )}
    </PanelCard>
  );
}

function Stepper({ label, unit, value, min, max, onChange }: { label: string; unit: string; value: number; min: number; max: number; onChange: (v: number) => void }) {
  const set = (v: number) => onChange(Math.min(max, Math.max(min, v)));
  return (
    <div className="pn-step" onWheel={(e) => set(value + (e.deltaY < 0 ? 1 : -1))}>
      <span>{label}</span>
      <button className="wt-btn" onClick={() => set(value - 1)} aria-label="Menos">
        −
      </button>
      <b>
        {value} <small>{unit}</small>
      </b>
      <button className="wt-btn" onClick={() => set(value + 1)} aria-label="Más">
        +
      </button>
    </div>
  );
}
