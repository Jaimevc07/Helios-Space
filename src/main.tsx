import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Shell } from "./shell/Shell";
import { DockWindow } from "./shell/DockWindow";
import { TopBarWindow } from "./shell/TopBar";
import { Flyout } from "./shell/Flyout";
import { Panel } from "./shell/Panel";
import { Splash } from "./shell/Splash";
import { WidgetWindow } from "./shell/widgets";
import { isWidgetKind } from "./lib/widgets";
import "./styles.css";

// Desktop mode: "dock" and one "topbar" / "topbar-N" per monitor, always on top, over the Windows desktop.
// "widget-<kind>": one per desktop widget, pinned to the Windows desktop under every app.
// "main": the Helios window (windowed mode, Ctrl+Alt+H): background, top bar and dock inside it.
const label = getCurrentWindow().label;
const widget = label.startsWith("widget-") ? label.slice("widget-".length) : "";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {label === "splash" ? (
      <Splash />
    ) : label === "dock" ? (
      <DockWindow />
    ) : label.startsWith("topbar") ? (
      <TopBarWindow />
    ) : label === "flyout" ? (
      <Flyout />
    ) : label === "panel" ? (
      <Panel />
    ) : isWidgetKind(widget) ? (
      <WidgetWindow kind={widget} />
    ) : (
      <Shell />
    )}
  </React.StrictMode>,
);
