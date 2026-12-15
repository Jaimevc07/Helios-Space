import { useEffect, useRef, useState } from "react";
import { currentMonitor, getCurrentWindow } from "@tauri-apps/api/window";
import { api } from "../lib/api";

/**
 * The wallpaper, blurred once: drawn small on a canvas with a blur and handed out as an image. Showing a
 * pre-blurred picture costs nothing per frame (a CSS `filter: blur()` over a monitor-sized layer, in every widget
 * and the top bar, would be redone by the GPU all the time). One per window, shared by everything in it.
 */
let blurred: Promise<string | null> | null = null;

function blurWallpaper(): Promise<string | null> {
  return (blurred ??= api
    .splashWallpaper()
    .then(
      (src) =>
        src &&
        new Promise<string | null>((resolve) => {
          const img = new Image();
          img.onload = () => {
            const w = 384;
            const h = Math.round((w * img.naturalHeight) / img.naturalWidth);
            const c = document.createElement("canvas");
            c.width = w;
            c.height = h;
            const ctx = c.getContext("2d");
            if (!ctx) return resolve(null);
            ctx.filter = "blur(6px) saturate(1.4)";
            // A little larger than the canvas so the blur does not darken the edges.
            ctx.drawImage(img, -12, -12, w + 24, h + 24);
            resolve(c.toDataURL("image/jpeg", 0.86));
          };
          img.onerror = () => resolve(null);
          img.src = src;
        }),
    )
    .catch(() => null));
}

/**
 * Frosted glass for Helios surfaces that sit on the wallpaper (desktop widgets, the top bar). A transparent window
 * cannot blur the desktop behind it, so the glass shows the very piece of the (blurred) wallpaper that lies behind
 * the window: the whole wallpaper laid over the monitor, shifted by where the window is. It follows the window when
 * it moves. `live` false (inside the Helios window, windowed mode): just the tint.
 */
export function WallGlass({ tone, live = true, className = "" }: { tone: "light" | "dark" | "bar"; live?: boolean; className?: string }) {
  const ref = useRef<HTMLDivElement>(null);
  const [wall, setWall] = useState<string | null>(null);
  // Where the window is on its monitor, and the monitor's size (CSS px).
  const [geo, setGeo] = useState<{ x: number; y: number; w: number; h: number } | null>(null);
  // Where the glass itself is inside the window (the dock bar sits at the bottom of a taller window).
  const [inner, setInner] = useState({ x: 0, y: 0 });

  useEffect(() => {
    if (!live) return;
    let alive = true;
    blurWallpaper().then((w) => alive && setWall(w));
    const win = getCurrentWindow();
    const measure = async () => {
      const [pos, mon] = await Promise.all([win.outerPosition(), currentMonitor()]);
      if (!mon || !alive) return;
      const s = mon.scaleFactor;
      setGeo({ x: (pos.x - mon.position.x) / s, y: (pos.y - mon.position.y) / s, w: mon.size.width / s, h: mon.size.height / s });
    };
    measure().catch(() => {});
    const un = win.onMoved(() => void measure().catch(() => {}));

    // The glass's own place in the window: again when it resizes (the dock grows with its apps) or after a slide.
    const place = () => {
      const r = ref.current?.getBoundingClientRect();
      if (r) setInner((p) => (p.x === r.left && p.y === r.top ? p : { x: r.left, y: r.top }));
    };
    place();
    const ro = new ResizeObserver(place);
    if (ref.current) ro.observe(ref.current);
    document.addEventListener("transitionend", place);
    window.addEventListener("resize", place);
    return () => {
      alive = false;
      void un.then((f) => f());
      ro.disconnect();
      document.removeEventListener("transitionend", place);
      window.removeEventListener("resize", place);
    };
  }, [live]);

  return (
    <div ref={ref} className={`wg ${tone} ${className}`} aria-hidden>
      {wall && geo && (
        <div
          className="wg-wall"
          style={{ left: -(geo.x + inner.x), top: -(geo.y + inner.y), width: geo.w, height: geo.h, backgroundImage: `url(${wall})` }}
        />
      )}
      <div className="wg-tint" />
    </div>
  );
}
