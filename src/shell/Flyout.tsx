import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, type FlyoutKind, type LayoutPreview, type TrayIcon, type WidgetLayouts } from "../lib/api";
import { WIDGET_KINDS, WIDGET_NAMES } from "../lib/widgets";
import { BluetoothCard } from "./cards/BluetoothCard";
import { ErrorLine, Toggle, errorText, usePoll } from "./cards/common";
import { BatteryCard, CalendarCard, PowerCard, SoundCard } from "./cards/SystemCards";
import { WifiCard } from "./cards/WifiCard";
import { WidgetsIcon } from "./StatusIcons";
import { useEnabledWidgets } from "./widgets";

// ───────────── Widgets gallery ─────────────

const WIDGET_HINTS: Record<(typeof WIDGET_KINDS)[number], string> = {
  clock: "Diez estilos: analógicos, digitales y en palabras",
  battery: "Portátil y dispositivos Bluetooth",
  sound: "Volumen de la salida de audio",
  brightness: "Solo pantallas que lo permiten",
  internet: "Red y velocidad en vivo",
  weather: "Temperatura y pronóstico de tu ciudad",
  timer: "Cuenta regresiva con aviso",
  todo: "Lista de pendientes",
  notes: "Bloc de notas",
};

function WidgetsCard() {
  const [enabled, setEnabled] = useEnabledWidgets();
  const [error, setError] = useState<string | null>(null);
  const set = (kind: (typeof WIDGET_KINDS)[number], on: boolean) => {
    setError(null);
    api.setWidgetEnabled(kind, on).then(setEnabled, (e) => setError(String(e)));
  };
  return (
    <div className="qc">
      <header className="qc-head">
        <span className="qc-icon">
          <WidgetsIcon />
        </span>
        <span className="qc-title">
          <b>Widgets</b>
          <small>En el escritorio de Windows</small>
        </span>
        <button
          className="qc-mini head"
          title="Mover, quitar u organizar los widgets"
          onClick={() => api.setWidgetsEditing(true).then(() => api.closeFlyout())}
        >
          Editar
        </button>
      </header>
      <ul className="qc-list">
        {WIDGET_KINDS.map((k) => (
          <li key={k}>
            <div className="qc-row">
              <span className="qc-name">
                {WIDGET_NAMES[k]}
                <small className="qc-hint">{WIDGET_HINTS[k]}</small>
              </span>
              <Toggle on={enabled.includes(k)} onChange={(on) => set(k, on)} />
            </div>
          </li>
        ))}
      </ul>
      <ErrorLine text={error} />
    </div>
  );
}

// ───────────── Widget arrangements ─────────────

/** A thumbnail of the screen's grid with the widgets where this arrangement puts them. */
function LayoutThumb({ cols, rows, layout }: { cols: number; rows: number; layout: LayoutPreview }) {
  const cells = [];
  for (let r = 0; r < rows; r++) for (let c = 0; c < cols; c++) cells.push(<rect key={`${c}-${r}`} x={c + 0.12} y={r + 0.12} width={0.76} height={0.76} rx={0.18} className="ly-cell" />);
  return (
    <svg viewBox={`-0.1 -0.1 ${cols + 0.2} ${rows + 0.2}`} className="ly-thumb" preserveAspectRatio="xMidYMid meet" aria-hidden>
      {cells}
      {layout.items.map(([kind, c, r, w, h]) => (
        <rect key={kind} x={c + 0.08} y={r + 0.08} width={w - 0.16} height={h - 0.16} rx={0.22} className={`ly-widget ly-${kind}`} />
      ))}
    </svg>
  );
}

/** Edit mode: the six arrangements, each drawn with the user's own widgets on this screen. */
function LayoutsCard() {
  const [data, setData] = useState<WidgetLayouts | null>(null);
  const [active, setActive] = useState<string | null>(null);
  useEffect(() => {
    api.widgetLayouts().then((d) => {
      setData(d);
      setActive(d?.active ?? null);
    }, () => {});
  }, []);
  const choose = (id: string) => {
    setActive(id);
    api.setWidgetLayout(id).catch(() => {});
  };
  return (
    <div className="qc">
      <header className="qc-head">
        <span className="qc-icon">
          <WidgetsIcon />
        </span>
        <span className="qc-title">
          <b>Distribución</b>
          <small>Cómo se ordenan tus widgets</small>
        </span>
      </header>
      {data ? (
        <div className="ly-grid">
          {data.layouts.map((l) => (
            <button key={l.id} className={`ly-tile ${active === l.id ? "on" : ""}`} onClick={() => choose(l.id)}>
              <LayoutThumb cols={data.cols} rows={data.rows} layout={l} />
              <span>{l.name}</span>
            </button>
          ))}
        </div>
      ) : (
        <p className="qc-empty">Los widgets están en la ventana de Helios</p>
      )}
      <small className="ly-hint">Al soltar un widget se acomoda solo en el espacio libre más cercano.</small>
    </div>
  );
}

// ───────────── Hidden icons (notification area) ─────────────

const loadTray = () => api.trayIcons();

/** The programs' tray icons (Steam, OneDrive…): click = open, right click = their menu, like in Windows. */
function TrayCard() {
  const [icons] = usePoll(loadTray, null as TrayIcon[] | null, 1000);
  const [error, setError] = useState<string | null>(null);
  const click = (id: string, button: "left" | "right" | "double") => {
    setError(null);
    api.trayClick(id, button).catch((e) => setError(errorText(e)));
  };
  return (
    <div className="qc tray">
      {icons && icons.length === 0 ? (
        <p className="qc-empty">No hay íconos de aplicaciones</p>
      ) : (
        <div className="tray-grid">
          {(icons ?? []).map((i) => (
            <button
              key={i.id}
              className="tray-btn"
              title={i.tip}
              aria-label={i.tip}
              onClick={(e) => e.detail <= 1 && click(i.id, "left")}
              onDoubleClick={() => click(i.id, "double")}
              onContextMenu={(e) => {
                e.preventDefault();
                click(i.id, "right");
              }}
            >
              <img src={i.icon} alt="" draggable={false} />
            </button>
          ))}
        </div>
      )}
      <ErrorLine text={error} />
    </div>
  );
}

const CARDS: Record<FlyoutKind, () => ReactNode> = {
  tray: () => <TrayCard />,
  layouts: () => <LayoutsCard />,
  widgets: () => <WidgetsCard />,
  wifi: () => <WifiCard />,
  bluetooth: () => <BluetoothCard />,
  sound: () => <SoundCard />,
  battery: () => <BatteryCard />,
  calendar: () => <CalendarCard />,
  power: () => <PowerCard />,
};

/** Page of the "flyout" window: the quick settings card for the icon that was clicked. */
export function Flyout() {
  const [kind, setKind] = useState<FlyoutKind | null>(null);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    document.documentElement.classList.add("flyout-page");
    const uns = [listen<FlyoutKind>("flyout-show", (e) => setKind(e.payload)), listen("flyout-hide", () => setKind(null))];
    api.flyoutKind().then((k) => k && setKind(k), () => {}); // in case the first "flyout-show" came before we listened
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && api.closeFlyout();
    window.addEventListener("keydown", onKey);
    return () => {
      uns.forEach((u) => void u.then((f) => f()));
      window.removeEventListener("keydown", onKey);
    };
  }, []);

  // Fit the window to the card, now and whenever its content changes.
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el || !kind) return;
    const report = () => api.flyoutSize(Math.ceil(el.getBoundingClientRect().height));
    report();
    const ro = new ResizeObserver(report);
    ro.observe(el);
    return () => ro.disconnect();
  }, [kind]);

  return (
    <div ref={ref} className="qc-host" key={kind ?? "none"}>
      {kind && CARDS[kind]()}
    </div>
  );
}
