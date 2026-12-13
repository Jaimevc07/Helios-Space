import { useEffect, useState, type WheelEvent } from "react";
import { monthGrid, sameDay } from "../lib/topbar";
import { parseYmd, ymd } from "../lib/planner";

/** The round check of a task. */
export function TodoCheck({ done, onToggle }: { done: boolean; onToggle: () => void }) {
  return (
    <button className={`wn-check ${done ? "on" : ""}`} aria-label={done ? "Marcar pendiente" : "Marcar hecha"} onClick={onToggle}>
      {done && (
        <svg viewBox="0 0 24 24" width="10" height="10" fill="none" stroke="currentColor" strokeWidth="3.4" strokeLinecap="round" strokeLinejoin="round">
          <path d="M5 12.5l4.5 4.5L19 7.5" />
        </svg>
      )}
    </button>
  );
}

const pad = (n: number) => String(n).padStart(2, "0");

/**
 * Hour and minutes as two small fields (no native picker: its pop-up would take the focus away from the panel).
 * Type, or use the wheel (minutes go by 5). `value` "HH:MM" or undefined; empty fields → undefined.
 */
export function TimeField({ value, onChange }: { value: string | undefined; onChange: (v: string | undefined) => void }) {
  const [h, setH] = useState("");
  const [m, setM] = useState("");
  useEffect(() => {
    const [vh, vm] = value ? value.split(":") : ["", ""];
    setH(vh);
    setM(vm);
  }, [value]);

  const commit = (hh: string, mm: string) => {
    if (hh === "" && mm === "") return onChange(undefined);
    const hn = Math.min(23, Math.max(0, Number(hh) || 0));
    const mn = Math.min(59, Math.max(0, Number(mm) || 0));
    onChange(`${pad(hn)}:${pad(mn)}`);
  };
  const wheel = (part: "h" | "m") => (e: WheelEvent) => {
    const up = e.deltaY < 0;
    const hn = Number(h) || 0;
    const mn = Number(m) || 0;
    if (part === "h") commit(String((hn + (up ? 1 : 23)) % 24), String(mn));
    else commit(String(hn), String(((Math.round(mn / 5) * 5 + (up ? 5 : 55)) % 60)));
  };
  const digits = (s: string) => s.replace(/\D/g, "").slice(0, 2);

  return (
    <span className="pl-time">
      <input
        value={h}
        placeholder="hh"
        inputMode="numeric"
        aria-label="Hora"
        onChange={(e) => setH(digits(e.target.value))}
        onBlur={() => commit(h, m)}
        onKeyDown={(e) => e.key === "Enter" && (e.preventDefault(), commit(h, m))}
        onWheel={wheel("h")}
      />
      :
      <input
        value={m}
        placeholder="mm"
        inputMode="numeric"
        aria-label="Minutos"
        onChange={(e) => setM(digits(e.target.value))}
        onBlur={() => commit(h, m)}
        onKeyDown={(e) => e.key === "Enter" && (e.preventDefault(), commit(h, m))}
        onWheel={wheel("m")}
      />
    </span>
  );
}

const WEEKDAYS = ["L", "M", "X", "J", "V", "S", "D"];
const monthFmt = new Intl.DateTimeFormat("es-CO", { month: "long", year: "numeric" });
const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

/** A small month to pick a day (AAAA-MM-DD); days in `marked` get a dot. */
export function DayPicker({ value, onPick, marked }: { value: string | undefined; onPick: (day: string) => void; marked?: Set<string> }) {
  const today = new Date();
  const start = value ? parseYmd(value) : today;
  const [shown, setShown] = useState({ y: start.getFullYear(), m: start.getMonth() });
  const go = (delta: number) =>
    setShown(({ y, m }) => {
      const d = new Date(y, m + delta, 1);
      return { y: d.getFullYear(), m: d.getMonth() };
    });
  return (
    <div className="pl-cal">
      <div className="pl-cal-nav">
        <b>{cap(monthFmt.format(new Date(shown.y, shown.m, 1)))}</b>
        <button className="cal-arrow" title="Mes anterior" onClick={() => go(-1)}>
          ‹
        </button>
        <button className="cal-arrow" title="Mes siguiente" onClick={() => go(1)}>
          ›
        </button>
      </div>
      <div className="pl-cal-grid" onWheel={(e) => go(e.deltaY > 0 ? 1 : -1)}>
        {WEEKDAYS.map((d) => (
          <span key={d} className="cal-wd">
            {d}
          </span>
        ))}
        {monthGrid(shown.y, shown.m)
          .flat()
          .map((d) => {
            const key = ymd(d);
            return (
              <button
                key={key}
                className={`pl-day ${d.getMonth() !== shown.m ? "out" : ""} ${sameDay(d, today) ? "today" : ""} ${key === value ? "sel" : ""} ${marked?.has(key) ? "dot" : ""}`}
                onClick={() => onPick(key)}
              >
                {d.getDate()}
              </button>
            );
          })}
      </div>
    </div>
  );
}
