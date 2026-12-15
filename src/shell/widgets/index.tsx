import { useEffect, useState, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "../../lib/api";
import type { WidgetKind } from "../../lib/widgets";
import { BatteryWidget } from "./BatteryWidget";
import { ClockWidget } from "./ClockWidget";
import { BrightnessWidget, SoundWidget } from "./ControlWidgets";
import { InternetWidget } from "./InternetWidget";
import { NotesWidget, TodoWidget } from "./NoteWidgets";
import { TimerWidget } from "./TimerWidget";
import { WeatherWidget } from "./WeatherWidget";
import { useReportPainted } from "../Splash";
import { WidgetContext } from "./WidgetFrame";

const WIDGETS: Record<WidgetKind, () => ReactNode> = {
  clock: () => <ClockWidget />,
  battery: () => <BatteryWidget />,
  sound: () => <SoundWidget />,
  brightness: () => <BrightnessWidget />,
  internet: () => <InternetWidget />,
  weather: () => <WeatherWidget />,
  timer: () => <TimerWidget />,
  todo: () => <TodoWidget />,
  notes: () => <NotesWidget />,
};

/** Page of a "widget-<kind>" window (desktop mode): transparent, pinned to the desktop under every app, movable. */
export function WidgetWindow({ kind }: { kind: WidgetKind }) {
  useReportPainted();
  useEffect(() => {
    document.documentElement.classList.add("widget-page");
  }, []);
  return <WidgetContext.Provider value={{ kind, movable: true }}>{WIDGETS[kind]()}</WidgetContext.Provider>;
}

/** The enabled widgets, kept current when they are turned on or off anywhere. */
export function useEnabledWidgets() {
  const [enabled, setEnabled] = useState<WidgetKind[]>([]);
  useEffect(() => {
    api.widgetsConfig().then(setEnabled, () => {});
    const un = listen<WidgetKind[]>("widgets-changed", (e) => setEnabled(e.payload));
    return () => void un.then((f) => f());
  }, []);
  return [enabled, setEnabled] as const;
}

/** Windowed mode: the enabled widgets drawn inside Helios, in a fixed grid at the top right (not movable). */
export function WidgetsHome() {
  const [enabled] = useEnabledWidgets();
  return (
    <div className="wh">
      {enabled.map((kind) => (
        <div key={kind} className={`wh-cell wh-${kind}`}>
          <WidgetContext.Provider value={{ kind, movable: false }}>{WIDGETS[kind]()}</WidgetContext.Provider>
        </div>
      ))}
    </div>
  );
}
