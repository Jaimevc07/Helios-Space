import { createContext, useContext, useEffect, useRef, useState, type CSSProperties, type MouseEvent, type PointerEvent, type ReactNode, type WheelEvent } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "../../lib/api";
import { WIDGET_SIZES, type WidgetKind } from "../../lib/widgets";
import { WallGlass } from "../WallGlass";

/** Which widget is rendering, and whether it lives in its own desktop window (movable) or inside Helios. */
export const WidgetContext = createContext<{ kind: WidgetKind; movable: boolean }>({ kind: "battery", movable: false });

/** Edit mode, shared by every widget (and the top bar, which shows "Organizar" / "Listo" meanwhile). */
export function useWidgetsEditing() {
  const [editing, setEditing] = useState(false);
  useEffect(() => {
    api.widgetsEditing().then(setEditing, () => {});
    const un = listen<boolean>("widgets-editing", (e) => setEditing(e.payload));
    return () => void un.then((f) => f());
  }, []);
  return editing;
}

/**
 * The card every widget is drawn in, exactly its size. In its own desktop window it also has edit mode, one for
 * all the widgets: a pencil shows on hover; in edit mode dragging a card moves that widget (Windows moves the
 * window, Rust remembers the place), ✕ removes it and ✓ finishes for all. While a frame is shown its window catches
 * the mouse; a widget with nothing to show renders no frame and its window lets every click through.
 */
export function WidgetFrame({
  className = "",
  children,
  size: sizeOverride,
  bare = false,
}: {
  className?: string;
  children: ReactNode;
  /** A size other than the kind's (the clock sizes itself by style). */
  size?: { w: number; h: number };
  /** No card: the content sits right on the wallpaper (the clock). */
  bare?: boolean;
}) {
  const { kind, movable } = useContext(WidgetContext);
  const editing = useWidgetsEditing() && movable;
  const size = sizeOverride ?? WIDGET_SIZES[kind];

  useEffect(() => {
    if (!movable) return;
    api.widgetInteractive(true).catch(() => {});
    // Once more a moment later: a quick unmount / mount (React's dev double mount, hot reload) sends on, off, on,
    // and when the calls arrive out of order the window was left click-through — the clock never saw the mouse.
    const again = window.setTimeout(() => api.widgetInteractive(true).catch(() => {}), 400);
    return () => {
      clearTimeout(again);
      api.widgetInteractive(false).catch(() => {});
    };
  }, [movable]);

  const onMouseDown = (e: MouseEvent) => {
    if (!editing || e.button !== 0 || (e.target as HTMLElement).closest(".wf-btn")) return;
    e.preventDefault();
    api.widgetDrag().catch(() => {});
  };

  return (
    <section
      className={`wf ${bare ? "bare" : ""} ${className} ${editing ? "editing" : ""}`}
      style={{ width: size.w, height: size.h }}
      onMouseDown={onMouseDown}
    >
      {/* Frosted dark glass over the wallpaper (bare widgets — the clock — bring their own look). */}
      {!bare && <WallGlass tone="dark" live={movable} />}
      {children}
      {movable && editing && (
        <button className="wf-btn wf-remove" title="Quitar widget" aria-label="Quitar widget" onClick={() => api.setWidgetEnabled(kind, false).catch(() => {})}>
          <svg viewBox="0 0 24 24" width="10" height="10" fill="none" stroke="currentColor" strokeWidth="3" strokeLinecap="round">
            <path d="M6 6l12 12M18 6L6 18" />
          </svg>
        </button>
      )}
      {movable && (
        <button
          className="wf-btn wf-edit"
          title={editing ? "Listo" : "Editar widgets: moverlos, quitarlos u organizarlos"}
          aria-label={editing ? "Listo" : "Editar widgets"}
          onClick={() => api.setWidgetsEditing(!editing).catch(() => {})}
        >
          {editing ? (
            <svg viewBox="0 0 24 24" width="12" height="12" fill="none" stroke="currentColor" strokeWidth="2.6" strokeLinecap="round" strokeLinejoin="round">
              <path d="M5 12.5l4.5 4.5L19 7.5" />
            </svg>
          ) : (
            <svg viewBox="0 0 24 24" width="11" height="11" fill="currentColor">
              <path d="M15.2 4.3a2.2 2.2 0 0 1 3.1 0l1.4 1.4a2.2 2.2 0 0 1 0 3.1L9.4 19.1 4 20l.9-5.4z" />
            </svg>
          )}
        </button>
      )}
    </section>
  );
}

/** Small title row: icon + name. */
export function WidgetHead({ icon, title, right }: { icon: ReactNode; title: string; right?: ReactNode }) {
  return (
    <header className="wf-head">
      <span className="wf-head-icon">{icon}</span>
      <span className="wf-title">{title}</span>
      {right}
    </header>
  );
}

/**
 * A thick pill that fills from the left, like the sliders of the iOS Control Center: press or drag anywhere on it,
 * or use the wheel. Works without keyboard focus (most widget windows never take it).
 */
export function PillSlider({ value, onChange, icon, label }: { value: number; onChange: (v: number) => void; icon?: ReactNode; label: string }) {
  const ref = useRef<HTMLDivElement>(null);
  const at = (x: number) => {
    const r = ref.current!.getBoundingClientRect();
    return Math.round(Math.max(0, Math.min(1, (x - r.left) / r.width)) * 100);
  };
  const down = (e: PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    onChange(at(e.clientX));
  };
  const move = (e: PointerEvent<HTMLDivElement>) => {
    if (e.currentTarget.hasPointerCapture(e.pointerId)) onChange(at(e.clientX));
  };
  const wheel = (e: WheelEvent) => onChange(Math.max(0, Math.min(100, value + (e.deltaY < 0 ? 5 : -5))));
  return (
    <div
      ref={ref}
      className="pill"
      role="slider"
      aria-label={label}
      aria-valuenow={value}
      aria-valuemin={0}
      aria-valuemax={100}
      onPointerDown={down}
      onPointerMove={move}
      onWheel={wheel}
      style={{ "--p": `${value}%` } as CSSProperties}
    >
      <span className="pill-fill" />
      {icon && <span className="pill-icon">{icon}</span>}
    </div>
  );
}

/**
 * Sends values to a slow setter (WMI, audio) without queueing every intermediate one while dragging: at most one
 * call in flight, and when it ends only the latest value is sent.
 */
export function useLatestSender(send: (v: number) => Promise<unknown>, done?: () => void) {
  const state = useRef<{ busy: boolean; next: number | null }>({ busy: false, next: null });
  const sendRef = useRef(send);
  sendRef.current = send;
  return (v: number) => {
    const s = state.current;
    if (s.busy) {
      s.next = v;
      return;
    }
    s.busy = true;
    const run = (x: number) =>
      sendRef.current(x)
        .catch(() => {})
        .finally(() => {
          if (s.next !== null) {
            const n = s.next;
            s.next = null;
            run(n);
          } else {
            s.busy = false;
            done?.();
          }
        });
    run(v);
  };
}
