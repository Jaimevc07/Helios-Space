import { useContext, useEffect, useState, type WheelEvent } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "../../lib/api";
import {
  CLOCK_STYLES,
  DEFAULT_CLOCK_STYLE,
  clockParts,
  clockStyleWide,
  handAngles,
  isClockStyle,
  nextClockStyle,
  timeInWords,
  type ClockStyle,
} from "../../lib/clock";
import { WallGlass } from "../WallGlass";
import { useStored } from "./useStored";
import { WidgetContext, WidgetFrame } from "./WidgetFrame";

/** The current time, updated right on each second. */
function useNow(): Date {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    let id = 0;
    const tick = () => {
      setNow(new Date());
      id = window.setTimeout(tick, 1000 - (Date.now() % 1000) + 5);
    };
    id = window.setTimeout(tick, 1000 - (Date.now() % 1000) + 5);
    return () => clearTimeout(id);
  }, []);
  return now;
}

/** The style, kept by Rust (it decides the widget's size) and shared by every window. */
function useClockStyle(): [ClockStyle, (s: ClockStyle) => void] {
  const [style, setStyle] = useState<ClockStyle>(DEFAULT_CLOCK_STYLE);
  useEffect(() => {
    api.clockStyle().then((s) => isClockStyle(s) && setStyle(s), () => {});
    const un = listen<string>("clock-style", (e) => isClockStyle(e.payload) && setStyle(e.payload));
    return () => void un.then((f) => f());
  }, []);
  const set = (s: ClockStyle) => {
    setStyle(s);
    api.setClockStyle(s).catch(() => {});
  };
  return [style, set];
}

// ───────────── Faces ─────────────

function Hands({ now }: { now: Date }) {
  const a = handAngles(now);
  const hand = (angle: number, len: number, w: number, cls: string) => (
    <line x1={50} y1={54} x2={50} y2={50 - len} strokeWidth={w} strokeLinecap="round" className={cls} transform={`rotate(${angle} 50 50)`} />
  );
  return (
    <svg viewBox="0 0 100 100" className="ck-hands" aria-hidden>
      {Array.from({ length: 12 }, (_, i) => (
        <circle key={i} cx={50} cy={7} r={i % 3 ? 1.3 : 2.2} className="ck-tick" transform={`rotate(${i * 30} 50 50)`} />
      ))}
      {hand(a.hour, 24, 5, "ck-h")}
      {hand(a.minute, 36, 3.2, "ck-m")}
      {hand(a.second, 40, 1.2, "ck-s")}
      <circle cx={50} cy={50} r={3.2} className="ck-pin" />
    </svg>
  );
}

function Face({ style, now, h24, live }: { style: ClockStyle; now: Date; h24: boolean; live: boolean }) {
  const p = clockParts(now, h24);
  const ampm = h24 ? null : <span className="ck-ampm">{p.ampm}</span>;
  switch (style) {
    case "glass-stack":
      return (
        <>
          <WallGlass tone="light" live={live} />
          <div className="ck-face ck-gstack">
            <b>{p.hh2}</b>
            <b>{p.mm}</b>
          </div>
        </>
      );
    case "lock":
      return (
        <div className="ck-face ck-lock">
          <b>
            {p.hh}:{p.mm}
            {ampm}
          </b>
          <span>{p.long}</span>
        </div>
      );
    case "date-top":
      return (
        <div className="ck-face ck-datetop">
          <span>{p.short}</span>
          <b>
            {p.hh}:{p.mm}
            {ampm}
          </b>
        </div>
      );
    case "dark-glass":
      return (
        <>
          <WallGlass tone="dark" live={live} />
          <div className="ck-face ck-dglass">
            <b>
              {p.hh}:{p.mm}
              {ampm}
            </b>
            <span className="side">
              <em>{p.day}</em>
              {p.weekday}
            </span>
          </div>
        </>
      );
    case "outline":
      return (
        <div className="ck-face ck-outline">
          <b>
            {p.hh}:{p.mm}
          </b>
        </div>
      );
    case "white-stack":
      return (
        <div className="ck-face ck-wstack">
          <b>{p.hh2}</b>
          <b>{p.mm}</b>
        </div>
      );
    case "split":
      return (
        <div className="ck-face ck-split">
          <span className="h">{p.hh2}</span>
          <span className="m">{p.mm}</span>
          <span className="line" />
          <span className="info">
            <b>{p.weekday}</b>
            {p.dayMonth}
            {!h24 && <small>{p.ampm}</small>}
          </span>
        </div>
      );
    case "hands":
      return (
        <div className="ck-face">
          <Hands now={now} />
        </div>
      );
    case "words": {
      const [a, b, c] = timeInWords(now);
      return (
        <div className="ck-face ck-words">
          <p>
            {a}
            <br />
            <strong>{b}</strong>
            <br />
            {c}
          </p>
        </div>
      );
    }
    case "seconds":
      return (
        <div className="ck-face ck-secs">
          <span className="t">
            <b>
              {p.hh}:{p.mm}
            </b>
            <sup>{p.ss}</sup>
          </span>
          <span className="track">
            <span style={{ width: `${(now.getSeconds() / 59) * 100}%` }} />
          </span>
          <span className="d">
            {p.short}
            {!h24 && ` · ${p.ampm}`}
          </span>
        </div>
      );
  }
}

/**
 * A clock that sits on the wallpaper, in one of ten styles (some 1×1, some 2×1). On hover: ‹ › and the mouse
 * wheel switch the style, and "24 h / 12 h" switches the format.
 */
export function ClockWidget() {
  const { movable } = useContext(WidgetContext);
  const now = useNow();
  const [style, setStyle] = useClockStyle();
  const [h24, setH24] = useStored<boolean>("helios-clock-24h", true);
  const [flash, setFlash] = useState(0); // shows the style's name for a moment after a change
  const step = (n: number) => {
    setStyle(nextClockStyle(style, n));
    setFlash(Date.now());
  };
  const onWheel = (e: WheelEvent) => step(e.deltaY > 0 ? 1 : -1);
  const index = CLOCK_STYLES.findIndex((s) => s.id === style);
  const size = clockStyleWide(style) ? { w: 310, h: 149 } : { w: 149, h: 149 };

  return (
    <WidgetFrame bare size={size} className={`ck ck-style-${style} ${size.w > 149 ? "wide" : ""}`}>
      <div className="ck-body" onWheel={onWheel}>
        <Face style={style} now={now} h24={h24} live={movable} />
      </div>
      <button className="ck-arrow prev" aria-label="Estilo anterior" onClick={() => step(-1)}>
        <svg viewBox="0 0 24 24" width="12" height="12" fill="none" stroke="currentColor" strokeWidth="2.6" strokeLinecap="round" strokeLinejoin="round">
          <path d="M15 5l-7 7 7 7" />
        </svg>
      </button>
      <button className="ck-arrow next" aria-label="Estilo siguiente" onClick={() => step(1)}>
        <svg viewBox="0 0 24 24" width="12" height="12" fill="none" stroke="currentColor" strokeWidth="2.6" strokeLinecap="round" strokeLinejoin="round">
          <path d="M9 5l7 7-7 7" />
        </svg>
      </button>
      <div key={flash} className={`ck-foot ${flash ? "flash" : ""}`}>
        <span>
          {CLOCK_STYLES[index].name} · {index + 1}/{CLOCK_STYLES.length}
        </span>
        <button className="ck-fmt" title="Cambiar entre 24 y 12 horas" onClick={() => setH24(!h24)}>
          {h24 ? "24 h" : "12 h"}
        </button>
      </div>
    </WidgetFrame>
  );
}
