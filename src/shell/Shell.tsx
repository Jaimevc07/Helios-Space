import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "../lib/api";
import { AsciiBackground } from "./AsciiBackground";
import { WidgetsHome } from "./widgets";
import { Dock } from "./Dock";
import { TopBar } from "./TopBar";

/**
 * The Helios window, shown in windowed mode only (Ctrl+Alt+H or F11): background, top bar and dock. In desktop
 * mode this window is hidden — the top bars and the dock are their own always-on-top windows over the Windows desktop.
 */
export function Shell({ secondary = false }: { secondary?: boolean }) {
  const [desktopMode, setDesktopMode] = useState(true);

  useEffect(() => {
    if (secondary) return;
    api.desktopMode().then(setDesktopMode, () => {});
    const un = listen<boolean>("desktop-mode", (e) => setDesktopMode(e.payload));
    return () => void un.then((f) => f());
  }, [secondary]);

  // Inside this window: Ctrl+Alt+Q leaves Helios, F11 goes back to desktop mode (Ctrl+Alt+H works everywhere).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey && e.altKey && e.key.toLowerCase() === "q") api.quit();
      if (e.key === "F11") {
        e.preventDefault();
        api.toggleDesktopMode();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <div className={`shell ${secondary ? "secondary" : ""}`}>
      <div className="wallpaper">
        <AsciiBackground />
      </div>
      <TopBar />
      {!secondary && !desktopMode && (
        <>
          <WidgetsHome />
          <Dock />
        </>
      )}
    </div>
  );
}
