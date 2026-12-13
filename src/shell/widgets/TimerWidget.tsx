import { useEffect, useState, type WheelEvent } from "react";
import { api } from "../../lib/api";
import { PHASE_NAMES } from "../../lib/planner";
import { formatClock, timerAdd, timerLeft, timerPause, timerReset, timerStart, type TimerState } from "../../lib/widgets";
import { useTimer } from "../usePlanner";
import { ExpandIcon } from "./NoteWidgets";
import { WidgetFrame } from "./WidgetFrame";

const SIZE = 84;
const STROKE = 6;
const R = (SIZE - STROKE) / 2;
const C = 2 * Math.PI * R;

const icon = { viewBox: "0 0 24 24", width: 14, height: 14, fill: "none", stroke: "currentColor", strokeWidth: 2.4, strokeLinecap: "round" as const, strokeLinejoin: "round" as const };

/**
 * Countdown timer (or the pomodoro, when it is on). Idle: − / + (or the wheel over the ring) set the minutes, ▶
 * starts. Running: ❚❚ pauses, +1 adds a minute, ↺ resets. The top bar ends it (notification, next pomodoro phase);
 * when a plain timer ends the ring lights up until touched. ⤢ opens the pomodoro in the centred panel.
 */
export function TimerWidget() {
  const [timer, setTimer] = useTimer();
  const [now, setNow] = useState(() => Date.now());
  const running = timer.endsAt !== null;
  const done = !!timer.rang;
  const pomo = timer.mode === "pomodoro";

  useEffect(() => {
    if (!running) return;
    const id = setInterval(() => setNow(Date.now()), 250);
    return () => clearInterval(id);
  }, [running]);

  const left = timerLeft(timer, now);
  const paused = !running && timer.left < timer.duration;
  const progress = done ? 1 : timer.duration ? left / timer.duration : 0;
  const act = (f: (t: TimerState, now: number) => TimerState) => {
    const n = Date.now();
    setNow(n);
    setTimer((t) => ({ ...f(t, n), rang: false }));
  };
  const onWheel = (e: WheelEvent) => !running && act((t, n) => timerAdd(t, e.deltaY < 0 ? 60 : -60, n));

  return (
    <WidgetFrame className={`wt ${done ? "done" : ""} ${running ? "running" : ""} ${pomo ? `pomo ${timer.phase ?? "focus"}` : ""}`}>
      <button className="wn-open wt-open" title={pomo ? "Abrir pomodoro" : "Abrir temporizador y pomodoro"} aria-label="Abrir pomodoro" onClick={() => api.openPanel("pomodoro").catch(() => {})}>
        <ExpandIcon />
      </button>
      <div className="wt-ring" onWheel={onWheel} onClick={() => done && act((t) => t)} title={running ? undefined : "Rueda: cambiar minutos"}>
        <svg viewBox={`0 0 ${SIZE} ${SIZE}`} width={SIZE} height={SIZE}>
          <circle className="wt-track" cx={SIZE / 2} cy={SIZE / 2} r={R} strokeWidth={STROKE} />
          <circle
            className="wt-arc"
            cx={SIZE / 2}
            cy={SIZE / 2}
            r={R}
            strokeWidth={STROKE}
            strokeDasharray={`${C * progress} ${C}`}
            transform={`rotate(-90 ${SIZE / 2} ${SIZE / 2})`}
          />
        </svg>
        <span className="wt-time">
          {done ? "¡Listo!" : formatClock(left)}
          {pomo && !done && <small>{PHASE_NAMES[timer.phase ?? "focus"].split(" ")[0]}</small>}
        </span>
      </div>
      <div className="wt-controls">
        {running || paused ? (
          <button className="wt-btn" title="Reiniciar" onClick={() => act((t) => timerReset(t))}>
            <svg {...icon}>
              <path d="M4 12a8 8 0 1 0 2.5-5.8M4 4v4h4" />
            </svg>
          </button>
        ) : (
          <button className="wt-btn" title="Un minuto menos" onClick={() => act((t, n) => timerAdd(t, -60, n))}>
            <svg {...icon}>
              <path d="M6 12h12" />
            </svg>
          </button>
        )}
        {running ? (
          <button className="wt-btn main" title="Pausar" onClick={() => act(timerPause)}>
            <svg {...icon} fill="currentColor" stroke="none">
              <rect x="6.5" y="5" width="4" height="14" rx="1" />
              <rect x="13.5" y="5" width="4" height="14" rx="1" />
            </svg>
          </button>
        ) : (
          <button
            className="wt-btn main"
            title="Iniciar"
            onClick={() => act(timerStart)}
          >
            <svg {...icon} fill="currentColor" stroke="none">
              <path d="M8 5.5v13a1 1 0 0 0 1.5.9l10-6.5a1 1 0 0 0 0-1.8l-10-6.5A1 1 0 0 0 8 5.5z" />
            </svg>
          </button>
        )}
        <button className="wt-btn" title="Un minuto más" onClick={() => act((t, n) => timerAdd(t, 60, n))}>
          {running || paused ? (
            <span className="wt-plus1">+1</span>
          ) : (
            <svg {...icon}>
              <path d="M6 12h12M12 6v12" />
            </svg>
          )}
        </button>
      </div>
    </WidgetFrame>
  );
}
