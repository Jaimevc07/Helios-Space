import { useEffect, type MouseEvent } from "react";
import { api, type FlyoutKind } from "../lib/api";
import { Clock } from "./Clock";
import { HeliosMark } from "./HeliosMark";
import { useReportPainted } from "./Splash";
import { WallGlass } from "./WallGlass";
import { StatusIcons } from "./StatusIcons";
import { usePlannerTicker } from "./usePlanner";
import { useWidgetsEditing } from "./widgets/WidgetFrame";

/**
 * While the desktop widgets are in edit mode: what's going on, "Distribución" (the six arrangements) and "Listo"
 * (leave edit mode), centred in the top bar.
 */
function WidgetsEditBar() {
  const editing = useWidgetsEditing();
  if (!editing) return null;
  return (
    <span className="edit-bar">
      <span className="edit-bar-text">Editando widgets · arrastra y se acomodan solos</span>
      <button className="edit-bar-btn" title="Elegir cómo se ordenan los widgets" onClick={card("layouts")}>
        <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" strokeWidth="2" strokeLinejoin="round">
          <rect x="3.5" y="3.5" width="7" height="7" rx="1.5" />
          <rect x="13.5" y="3.5" width="7" height="7" rx="1.5" />
          <rect x="3.5" y="13.5" width="7" height="7" rx="1.5" />
          <rect x="13.5" y="13.5" width="7" height="7" rx="1.5" />
        </svg>
        Distribución
      </button>
      <button className="edit-bar-btn primary" onClick={() => api.setWidgetsEditing(false)}>
        Listo
      </button>
    </span>
  );
}

/** Open (or close, when it is already open) the card under the clicked button. */
const card = (kind: FlyoutKind) => (e: MouseEvent<HTMLElement>) => {
  const r = e.currentTarget.getBoundingClientRect();
  api.openFlyout(kind, r.left + r.width / 2).catch(() => {});
};

/** Logo, system status (network, Bluetooth, sound, battery), the clock (calendar) and the power menu. Drawn in the desktop window, and — in desktop mode — in its own top window. */
export function TopBar() {
  usePlannerTicker();
  return (
    <header className="topbar">
      <span className="brand">
        <HeliosMark size={15} /> Helios
      </span>
      <WidgetsEditBar />
      <span className="topbar-right">
        <StatusIcons />
        <button className="topbar-btn clock-btn" title="Calendario" onClick={card("calendar")}>
          <Clock />
        </button>
        <button className="topbar-btn" title="Apagar, reiniciar, suspender…" onClick={card("power")}>
          <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round">
            <path d="M12 3v8" />
            <path d="M6.3 6.8a8 8 0 1 0 11.4 0" />
          </svg>
        </button>
      </span>
    </header>
  );
}

/** Page of a "topbar" / "topbar-N" window (desktop mode, one per monitor): always on top, apps maximize below it. */
export function TopBarWindow() {
  useReportPainted();
  useEffect(() => {
    document.documentElement.classList.add("topbar-page");
  }, []);
  // Its own window over the wallpaper (Helios reserves this strip, so nothing else is ever behind it): frosted glass.
  return (
    <>
      <WallGlass tone="bar" className="topbar-glass" />
      <TopBar />
    </>
  );
}
