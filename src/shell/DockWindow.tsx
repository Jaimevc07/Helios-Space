import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { Dock } from "./Dock";
import { useReportPainted } from "./Splash";

/**
 * The page of the "dock" window (desktop mode): a transparent, always-on-top strip along the bottom of the
 * primary monitor. It tells Rust where the dock is so the rest of the strip lets clicks through, and slides
 * down when Rust says so (auto-hide).
 */
export function DockWindow() {
  // Auto-hide (decided in Rust): slid down, only a sliver of the dock shows.
  const [hidden, setHidden] = useState(false);
  // An app is behind the dock (Rust): no wallpaper glass then, a plain dark tint.
  const [overApp, setOverApp] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useReportPainted();

  useEffect(() => {
    document.documentElement.classList.add("dock-page");
    const uns = [listen<boolean>("dock-autohide", (e) => setHidden(e.payload)), listen<boolean>("dock-over-app", (e) => setOverApp(e.payload))];
    return () => uns.forEach((u) => void u.then((f) => f()));
  }, []);

  // Report the dock's rect (plus a small margin) so only that area catches the mouse — where it sits when shown,
  // so the current slide offset is taken out.
  useEffect(() => {
    const host = ref.current;
    const el = host?.querySelector(".dock");
    if (!host || !el) return;
    const report = () => {
      const slide = new DOMMatrix(getComputedStyle(host).transform).m42;
      const b = el.getBoundingClientRect();
      const r = { left: b.left, top: b.top - slide, width: b.width, height: b.height };
      const m = 6;
      invoke("set_dock_hit", { x: r.left - m, y: r.top - m, w: r.width + 2 * m, h: r.height + 2 * m });
    };
    report();
    const ro = new ResizeObserver(report);
    ro.observe(el);
    window.addEventListener("resize", report);
    const id = setInterval(report, 1000); // never leave Rust with a stale rect
    return () => {
      ro.disconnect();
      clearInterval(id);
      window.removeEventListener("resize", report);
    };
  }, []);

  return (
    <div ref={ref} className={`dock-host ${hidden ? "hidden" : ""} ${overApp ? "over-app" : ""}`}>
      <Dock glass />
    </div>
  );
}
