import { useEffect, useRef } from "react";
import bgUrl from "../assets/home-bg.jpg";

/** Characters from dark to bright. */
const RAMP = " .'`,:;-~+=<>i!lI?7tfjrxnuvczYUJCLQ0OZmwqpdbkhao*#MW&8%B@";
const FONT = 9; // px
const FPS = 24;

interface Cell { r: number; g: number; b: number; l: number }

/**
 * Animated ASCII rendition of the home background image: the picture is sampled per character cell,
 * then a drifting "smoke" field, a slow light sweep along the ray and a few flickering glyphs make it move.
 */
export function AsciiBackground() {
  const canvas = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const cv = canvas.current!;
    const ctx = cv.getContext("2d")!;
    const img = new Image();
    img.src = bgUrl;

    let cols = 0, rows = 0, cw = 0, ch = 0, dpr = 1;
    let cells: Cell[] = [];
    let raf = 0, last = 0, alive = true;
    const mouse = { x: -1e4, y: -1e4 };
    const colorCache = new Map<number, string>();

    const sample = () => {
      if (!img.complete || !img.naturalWidth) return;
      dpr = window.devicePixelRatio || 1;
      const W = cv.clientWidth, H = cv.clientHeight;
      cv.width = Math.round(W * dpr);
      cv.height = Math.round(H * dpr);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.font = `${FONT}px "Cascadia Mono", Consolas, monospace`;
      ctx.textBaseline = "top";
      cw = ctx.measureText("M").width;
      ch = FONT * 1.18;
      cols = Math.ceil(W / cw);
      rows = Math.ceil(H / ch);

      // "cover" crop of the picture onto the character grid
      const off = document.createElement("canvas");
      off.width = cols;
      off.height = rows;
      const o = off.getContext("2d", { willReadFrequently: true })!;
      const scale = Math.max(W / img.naturalWidth, H / img.naturalHeight);
      const sw = W / scale, sh = H / scale;
      const sx = (img.naturalWidth - sw) / 2, sy = (img.naturalHeight - sh) / 2;
      o.drawImage(img, sx, sy, sw, sh, 0, 0, cols, rows);
      const data = o.getImageData(0, 0, cols, rows).data;
      cells = new Array(cols * rows);
      const lum: number[] = [];
      for (let i = 0; i < cols * rows; i++) {
        const r = data[i * 4], g = data[i * 4 + 1], b = data[i * 4 + 2];
        lum.push((0.2126 * r + 0.7152 * g + 0.0722 * b) / 255);
      }
      // Stretch contrast between the 8th and 99.5th percentile, then a gamma so shadows stay empty.
      const sorted = [...lum].sort((a, b) => a - b);
      const lo = sorted[Math.floor(sorted.length * 0.08)], hi = sorted[Math.floor(sorted.length * 0.995)];
      cells = lum.map((l, i) => {
        const v = Math.min(1, Math.max(0, (l - lo) / (hi - lo || 1)));
        return { r: data[i * 4], g: data[i * 4 + 1], b: data[i * 4 + 2], l: Math.pow(v, 1.45) };
      });
    };

    const color = (r: number, g: number, b: number, a: number) => {
      // Quantize so we reuse a small set of style strings.
      const q = ((r >> 3) << 15) | ((g >> 3) << 10) | ((b >> 3) << 5) | Math.round(a * 31);
      let s = colorCache.get(q);
      if (!s) {
        s = `rgba(${(r >> 3) << 3},${(g >> 3) << 3},${(b >> 3) << 3},${(Math.round(a * 31) / 31).toFixed(2)})`;
        colorCache.set(q, s);
      }
      return s;
    };

    const draw = (now: number) => {
      if (!alive) return;
      raf = requestAnimationFrame(draw);
      if (now - last < 1000 / FPS || !cells.length) return;
      last = now;
      const t = now / 1000;
      const W = cv.clientWidth, H = cv.clientHeight;
      ctx.clearRect(0, 0, W, H);

      // Light sweep travelling down the diagonal ray (top-left → bottom-center).
      const sweep = ((t * 0.12) % 1.4) - 0.2;
      const mcx = mouse.x / cw, mcy = mouse.y / ch;
      const n = RAMP.length - 1;

      for (let y = 0; y < rows; y++) {
        const ny = y / rows;
        for (let x = 0; x < cols; x++) {
          const c = cells[y * cols + x];
          const nx = x / cols;
          // drifting smoke
          const smoke =
            Math.sin(nx * 9 + t * 0.5 + Math.sin(ny * 5 - t * 0.3) * 1.5) * 0.5 +
            Math.cos(ny * 11 - t * 0.35 + nx * 3) * 0.5;
          let l = c.l * (0.84 + smoke * 0.18);
          // sweep along the ray
          const along = nx * 0.55 + ny * 0.6;
          const band = Math.exp(-((along - sweep) ** 2) / 0.004);
          l += band * c.l * 0.55;
          // soft glow around the pointer
          const dx = x - mcx, dy = (y - mcy) * 2;
          const d2 = dx * dx + dy * dy;
          if (d2 < 900) l += (1 - d2 / 900) * 0.18;
          if (l < 0.06) continue;
          let k = Math.min(n, Math.max(1, Math.round(l * n)));
          // a few glyphs flicker
          if (Math.random() < 0.004) k = 1 + ((Math.random() * n) | 0);
          const boost = 1.15 + band * 0.6;
          ctx.fillStyle = color(
            Math.min(255, c.r * boost + 18),
            Math.min(255, c.g * boost + 16),
            Math.min(255, c.b * boost + 14),
            Math.min(1, 0.22 + l * 0.95),
          );
          ctx.fillText(RAMP[k], x * cw, y * ch);
        }
      }
    };

    const onMove = (e: MouseEvent) => {
      const r = cv.getBoundingClientRect();
      mouse.x = e.clientX - r.left;
      mouse.y = e.clientY - r.top;
    };
    const onLeave = () => { mouse.x = mouse.y = -1e4; };
    const onVis = () => {
      if (document.hidden) cancelAnimationFrame(raf);
      else raf = requestAnimationFrame(draw);
    };

    img.onload = () => { sample(); raf = requestAnimationFrame(draw); };
    const ro = new ResizeObserver(() => sample());
    ro.observe(cv);
    window.addEventListener("mousemove", onMove);
    document.addEventListener("mouseleave", onLeave);
    document.addEventListener("visibilitychange", onVis);
    return () => {
      alive = false;
      cancelAnimationFrame(raf);
      ro.disconnect();
      window.removeEventListener("mousemove", onMove);
      document.removeEventListener("mouseleave", onLeave);
      document.removeEventListener("visibilitychange", onVis);
    };
  }, []);

  return <canvas ref={canvas} className="ascii-bg" aria-hidden />;
}
