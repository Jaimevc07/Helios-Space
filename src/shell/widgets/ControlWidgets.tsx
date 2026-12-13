import { useCallback, useEffect, useState } from "react";
import { api, type SystemStatus } from "../../lib/api";
import { SpeakerIcon } from "../StatusIcons";
import { PillSlider, useLatestSender, WidgetFrame, WidgetHead } from "./WidgetFrame";

/** Calls `load` now and every `ms` while mounted. */
export function usePolled<T>(load: () => Promise<T>, ms: number): [T | undefined, () => Promise<void>] {
  const [value, setValue] = useState<T | undefined>(undefined);
  const refresh = useCallback(() => load().then(setValue, () => {}), [load]);
  useEffect(() => {
    refresh();
    const id = setInterval(refresh, ms);
    return () => clearInterval(id);
  }, [refresh, ms]);
  return [value, refresh];
}

export function SunIcon({ size = 16 }: { size?: number }) {
  return (
    <svg viewBox="0 0 24 24" width={size} height={size} fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
      <circle cx="12" cy="12" r="4" fill="currentColor" />
      <path d="M12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4" />
    </svg>
  );
}

/** Output volume: big percentage, device name, slider; the speaker button mutes. Hidden without audio output. */
export function SoundWidget() {
  const [status, refresh] = usePolled<SystemStatus>(api.systemStatus, 2000);
  const [device] = usePolled<string | null>(api.audioDevice, 10_000);
  const [dragging, setDragging] = useState<number | null>(null);
  const send = useLatestSender(
    (v) => api.setVolume({ level: v, muted: v > 0 ? false : undefined }),
    () => void refresh().then(() => setDragging(null)),
  );

  const vol = status?.volume;
  if (!vol) return null;
  const shown = dragging ?? (vol.muted ? 0 : vol.level);

  return (
    <WidgetFrame className="wc">
      <WidgetHead
        icon={<SpeakerIcon level={shown} muted={vol.muted} />}
        title="Sonido"
      />
      <button
        className="wc-toggle"
        title={vol.muted ? "Activar sonido" : "Silenciar"}
        onClick={() => api.setVolume({ muted: !vol.muted }).finally(refresh)}
      >
        <span className="wc-big">
          {shown}
          <small>%</small>
        </span>
        <span className="wc-sub">{vol.muted ? "Silenciado" : (device ?? "Salida de audio")}</span>
      </button>
      <PillSlider
        value={shown}
        label="Volumen"
        icon={<SpeakerIcon level={shown} muted={vol.muted} />}
        onChange={(v) => {
          setDragging(v);
          send(v);
        }}
      />
    </WidgetFrame>
  );
}

/** Screen brightness. Hidden when the screen doesn't allow it (desktop monitors). */
export function BrightnessWidget() {
  const [level, refresh] = usePolled<number | null>(api.brightness, 5000);
  const [dragging, setDragging] = useState<number | null>(null);
  const send = useLatestSender(api.setBrightness, () => void refresh().then(() => setDragging(null)));

  if (level === undefined || level === null) return null;
  const shown = dragging ?? level;

  return (
    <WidgetFrame className="wc">
      <WidgetHead icon={<SunIcon />} title="Brillo" />
      <div className="wc-toggle static">
        <span className="wc-big">
          {shown}
          <small>%</small>
        </span>
        <span className="wc-sub">Pantalla integrada</span>
      </div>
      <PillSlider
        value={shown}
        label="Brillo"
        icon={<SunIcon size={14} />}
        onChange={(v) => {
          setDragging(v);
          send(v);
        }}
      />
    </WidgetFrame>
  );
}
