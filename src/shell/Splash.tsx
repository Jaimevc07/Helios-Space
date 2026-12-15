import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "../lib/api";

interface Progress {
  step: string;
  /** 0–1. */
  progress: number;
}

/** Pause on the full, bright logo before the veil fades (must stay below EXIT in splash.rs). */
const READY_MS = 700;

/**
 * Page of the "splash" window: the startup screen. A dark veil with the Helios logo "loading" (a comet of light
 * running around it), "Iniciando entorno de trabajo" and what is being prepared right now. Rust says what is
 * left ("splash-progress") and when everything is there ("splash-done"): the logo fills up, then the veil fades.
 */
export function Splash() {
  const [p, setP] = useState<Progress>({ step: "Preparando escritorio…", progress: 0.05 });
  const [phase, setPhase] = useState<"loading" | "ready" | "done">("loading");
  // The desktop wallpaper, blurred behind the logo. undefined = still loading (the page is transparent: the real
  // desktop shows); null = no picture (plain colour background): the dark veil instead.
  const [wall, setWall] = useState<string | null | undefined>(undefined);
  const [wallShown, setWallShown] = useState(false);

  useEffect(() => {
    api.splashWallpaper().then(setWall, () => setWall(null));
  }, []);

  useEffect(() => {
    document.documentElement.classList.add("splash-page");
    let timer = 0;
    const uns = [
      listen<Progress>("splash-progress", (e) => setP(e.payload)),
      listen("splash-done", () => {
        setP({ step: "Listo", progress: 1 });
        setPhase("ready");
        timer = window.setTimeout(() => setPhase("done"), READY_MS);
      }),
    ];
    return () => {
      clearTimeout(timer);
      uns.forEach((u) => void u.then((f) => f()));
    };
  }, []);

  return (
    <div className={`splash ${wall === null ? "veil" : ""} ${phase !== "loading" ? "ready" : ""} ${phase === "done" ? "done" : ""}`}>
      {wall && (
        <img className={`splash-wall ${wallShown ? "shown" : ""}`} src={wall} alt="" draggable={false} onLoad={() => setWallShown(true)} />
      )}
      <div className="splash-shade" />
      <div className="splash-center">
        <div className="splash-logo" aria-hidden>
          <div className="splash-base" />
          <div className="splash-comet" />
        </div>
        <div className="splash-text">
          <div className="splash-title">Iniciando entorno de trabajo</div>
          <div className="splash-bar">
            <span style={{ width: `${Math.round(p.progress * 100)}%` }} />
          </div>
          <div className="splash-step">
            <span key={p.step}>{p.step}</span>
          </div>
        </div>
      </div>
    </div>
  );
}

/** Top bar, dock and widget pages: tell Rust (and the startup screen) once the page has painted. */
export function useReportPainted() {
  useEffect(() => {
    let id = requestAnimationFrame(() => {
      id = requestAnimationFrame(() => void api.shellReady().catch(() => {}));
    });
    return () => cancelAnimationFrame(id);
  }, []);
}
