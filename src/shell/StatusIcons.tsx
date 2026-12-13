import { useCallback, useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type MouseEvent, type WheelEvent } from "react";
import { api, type FlyoutKind, type SystemStatus } from "../lib/api";
import { batteryState, batteryText, signalBars, type BatteryState } from "../lib/topbar";

const POLL_MS = 2000;
const WHEEL_STEP = 2; // % per wheel notch

export function useStatus() {
  const [status, setStatus] = useState<SystemStatus | null>(null);
  const refresh = useCallback(() => api.systemStatus().then(setStatus, () => {}), []);
  useEffect(() => {
    refresh();
    const id = setInterval(refresh, POLL_MS);
    return () => clearInterval(id);
  }, [refresh]);
  return { status, setStatus, refresh };
}

const svg = { viewBox: "0 0 24 24", width: 16, height: 16, fill: "none", stroke: "currentColor", strokeWidth: 1.8, strokeLinecap: "round" as const, strokeLinejoin: "round" as const };

/** Wi-Fi bars; `connecting` makes them light up in turn. Bars fade in and out when the signal changes. */
export function WifiIcon({ signal, connecting = false }: { signal: number; connecting?: boolean }) {
  const bars = signalBars(signal);
  const cls = (n: number) => `wifi-bar ${connecting || bars >= n ? "on" : ""}`;
  return (
    <svg {...svg} className={`wifi-icon ${connecting ? "connecting" : ""}`}>
      <path d="M2.5 9a14 14 0 0 1 19 0" className={cls(3)} />
      <path d="M5.5 12.5a9.5 9.5 0 0 1 13 0" className={cls(2)} />
      <path d="M8.6 16a5 5 0 0 1 6.8 0" className={cls(1)} />
      <circle cx="12" cy="19.3" r="1.1" fill="currentColor" stroke="none" />
    </svg>
  );
}

/** Chevron that opens the hidden icons (notification area) card. */
export function TrayChevronIcon() {
  return (
    <svg {...svg} width={15} height={15} strokeWidth={2}>
      <path d="M6.5 9.5 12 15l5.5-5.5" />
    </svg>
  );
}

export function NoNetworkIcon() {
  return (
    <svg {...svg}>
      <path d="M2.5 9a14 14 0 0 1 19 0" opacity=".3" />
      <path d="M5.5 12.5a9.5 9.5 0 0 1 13 0" opacity=".3" />
      <path d="M8.6 16a5 5 0 0 1 6.8 0" opacity=".3" />
      <path d="M4 4l16 16" />
    </svg>
  );
}

export function EthernetIcon() {
  return (
    <svg {...svg}>
      <rect x="4" y="5" width="16" height="11" rx="1.5" />
      <path d="M8 16v3M12 16v3M16 16v3M8 9h8" />
    </svg>
  );
}

export function BluetoothIcon({ on }: { on: boolean }) {
  return (
    <svg {...svg} style={{ opacity: on ? 1 : 0.45 }}>
      <path d="M7 7l10 10-5 4V3l5 4L7 17" />
      {!on && <path d="M3 3l18 18" />}
    </svg>
  );
}

export function SpeakerIcon({ level, muted }: { level: number; muted: boolean }) {
  return (
    <svg {...svg}>
      <path d="M4 9.5h3.5L12 5.5v13l-4.5-4H4z" fill="currentColor" fillOpacity=".15" />
      {muted ? (
        <path d="M16 9.5l5 5M21 9.5l-5 5" />
      ) : (
        <>
          {level > 0 && <path d="M15.5 9.5a3.5 3.5 0 0 1 0 5" />}
          {level > 33 && <path d="M17.8 7.3a6.5 6.5 0 0 1 0 9.4" />}
          {level > 66 && <path d="M20 5a9.6 9.6 0 0 1 0 14" />}
        </>
      )}
    </svg>
  );
}

export function WidgetsIcon() {
  return (
    <svg {...svg}>
      <rect x="3.5" y="3.5" width="7" height="7" rx="2" />
      <rect x="13.5" y="3.5" width="7" height="7" rx="3.5" />
      <rect x="3.5" y="13.5" width="17" height="7" rx="2" />
    </svg>
  );
}

const BATTERY_FILL: Record<BatteryState, string> = {
  charging: "#5fd48a",
  full: "currentColor",
  critical: "#ff6b7d",
  low: "#ff6b7d",
  saver: "#ffc94d",
  normal: "currentColor",
};

/** Battery with its state: charging (bolt with a sweep of light), plugged in and full (plug), saver (amber + leaf),
 * low (red), critical (red, pulsing). */
export function BatteryIcon({ battery }: { battery: NonNullable<SystemStatus["battery"]> }) {
  const state = batteryState(battery);
  const w = Math.max(1.5, (battery.percent / 100) * 15);
  return (
    <svg viewBox="0 0 28 14" width="25" height="13" fill="none" stroke="currentColor" strokeWidth="1.3" className={`battery-icon ${state}`}>
      <defs>
        <linearGradient id="bat-sweep" x1="0" x2="1" y1="0" y2="0">
          <stop offset="0" stopColor="#fff" stopOpacity="0" />
          <stop offset=".5" stopColor="#fff" stopOpacity=".75" />
          <stop offset="1" stopColor="#fff" stopOpacity="0" />
        </linearGradient>
        <clipPath id="bat-clip">
          <rect x="3.5" y="3.5" width={w} height="7" rx="1.5" />
        </clipPath>
      </defs>
      <rect x="1" y="1" width="22" height="12" rx="3" opacity=".7" />
      <path d="M25 5v4" strokeLinecap="round" opacity=".7" />
      <rect className="battery-level" x="3.5" y="3.5" width={w} height="7" rx="1.5" fill={BATTERY_FILL[state]} stroke="none" />
      {state === "charging" && (
        <>
          <rect className="battery-sweep" x="-6" y="3.5" width="6" height="7" fill="url(#bat-sweep)" stroke="none" clipPath="url(#bat-clip)" />
          <path d="M13.5 2.8l-3.2 4.6h3l-1.6 3.8 3.6-5h-3z" fill="#ffd34d" stroke="#111318" strokeWidth=".7" strokeLinejoin="round" />
        </>
      )}
      {state === "full" && <path d="M10.5 4.5v2M14.5 4.5v2M9.5 6.5h6v1.5a3 3 0 0 1-6 0zM12.5 11v1.6" stroke="#111318" strokeWidth="1.1" strokeLinecap="round" />}
      {state === "saver" && <path d="M9 10.5c0-3.5 2.5-6 7-6.2-.2 4.3-2.7 6.4-6.2 6.2M9 10.5l3.4-3.2" stroke="#111318" strokeWidth="1" strokeLinecap="round" strokeLinejoin="round" />}
    </svg>
  );
}

/**
 * A name next to an icon (network, Bluetooth device): cut with "…" when long, sliding in when it appears or
 * changes; on hover, a name that doesn't fit scrolls to show the rest.
 */
function StatusName({ text, tone }: { text: string; tone?: "warn" | "ok" }) {
  const ref = useRef<HTMLSpanElement>(null);
  const [shift, setShift] = useState(0);
  useLayoutEffect(() => {
    const el = ref.current;
    if (el) setShift(Math.min(0, el.clientWidth - el.scrollWidth));
  }, [text]);
  return (
    <span ref={ref} key={text} className={`st-name ${tone ?? ""} ${shift < 0 ? "overflow" : ""}`} style={{ "--shift": `${shift}px` } as CSSProperties}>
      <span>{text}</span>
    </span>
  );
}

/** A short message instead of the network name for a few seconds, when the connection drops or comes back. */
function useNetNotice(net: SystemStatus["network"] | undefined) {
  const prev = useRef<string | null>(null);
  const [notice, setNotice] = useState<{ text: string; tone: "warn" | "ok" } | null>(null);
  const kind = net?.kind;
  useEffect(() => {
    if (!kind) return;
    const was = prev.current;
    prev.current = kind;
    if (was === null || was === kind) return;
    if (kind === "none") setNotice({ text: "Sin conexión", tone: "warn" });
    else if (was === "none") setNotice({ text: "Conectado", tone: "ok" });
    else return;
    const id = setTimeout(() => setNotice(null), 4000);
    return () => clearTimeout(id);
  }, [kind]);
  return notice;
}

/** Network, Bluetooth, sound and battery, like the status area of a system bar. */
export function StatusIcons() {
  const { status, setStatus, refresh } = useStatus();
  const wheelAcc = useRef(0);

  const onWheel = (e: WheelEvent) => {
    const vol = status?.volume;
    if (!vol) return;
    wheelAcc.current += -e.deltaY / 100;
    const steps = Math.trunc(wheelAcc.current);
    if (!steps) return;
    wheelAcc.current -= steps;
    const level = Math.max(0, Math.min(100, vol.level + steps * WHEEL_STEP));
    setStatus({ ...status!, volume: { level, muted: level === 0 ? vol.muted : false } }); // feels instant
    api.setVolume({ level, muted: level > 0 ? false : undefined }).finally(refresh);
  };

  /** Open (or close, when it is already open) the quick settings card under the clicked icon. */
  const card = (kind: FlyoutKind) => (e: MouseEvent<HTMLElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    api.openFlyout(kind, r.left + r.width / 2).catch(() => {});
  };

  const notice = useNetNotice(status?.network);
  // The speaker gives a little nudge when the volume changes.
  const lastLevel = useRef<number | null>(null);
  const [nudge, setNudge] = useState(0);
  const level = status?.volume ? (status.volume.muted ? -1 : status.volume.level) : null;
  useEffect(() => {
    if (level !== null && lastLevel.current !== null && level !== lastLevel.current) setNudge((n) => n + 1);
    lastLevel.current = level;
  }, [level]);

  if (!status) return <span className="status" />;
  const { network: net, bluetooth: bt, volume: vol, battery: bat, btDevice } = status;

  const netTitle =
    net.kind === "wifi"
      ? `Wi-Fi: ${net.name ?? "conectado"} · señal ${net.signal ?? 0}%`
      : net.kind === "ethernet"
        ? `Ethernet: conectado${net.linkMbps ? ` · ${net.linkMbps >= 1000 ? `${net.linkMbps / 1000} Gbps` : `${net.linkMbps} Mbps`}` : ""}`
        : net.connecting
          ? "Conectando…"
          : "Sin conexión";
  const netName = notice?.text ?? (net.kind === "wifi" ? net.name : net.connecting ? "Conectando…" : null);

  return (
    <span className="status">
      <button className="st-item" title="Mostrar íconos ocultos" onClick={card("tray")}>
        <TrayChevronIcon />
      </button>

      <button className="st-item" title="Widgets del escritorio" onClick={card("widgets")}>
        <WidgetsIcon />
      </button>

      <button className={`st-item ${notice?.tone === "warn" ? "alert" : ""}`} title={netTitle} onClick={card("wifi")}>
        {net.kind === "wifi" ? (
          <WifiIcon signal={net.signal ?? 0} />
        ) : net.kind === "ethernet" ? (
          <EthernetIcon />
        ) : net.connecting ? (
          <WifiIcon signal={0} connecting />
        ) : (
          <NoNetworkIcon />
        )}
        {netName && <StatusName text={netName} tone={notice?.tone} />}
      </button>

      {bt !== null && (
        <button
          className="st-item"
          title={
            !bt
              ? "Bluetooth desactivado"
              : btDevice
                ? `Bluetooth: ${btDevice.name}${btDevice.count > 1 ? ` y ${btDevice.count - 1} más` : ""}`
                : "Bluetooth activado · nada conectado"
          }
          onClick={card("bluetooth")}
        >
          <BluetoothIcon on={bt} />
          {bt && btDevice && <StatusName text={btDevice.count > 1 ? `${btDevice.name} +${btDevice.count - 1}` : btDevice.name} />}
        </button>
      )}

      {vol && (
        <button
          className="st-item"
          title={`Volumen ${vol.muted ? "silenciado" : `${vol.level}%`} — rueda para ajustar`}
          onClick={card("sound")}
          onWheel={onWheel}
        >
          <span key={nudge} className={nudge ? "st-nudge" : undefined}>
            <SpeakerIcon level={vol.level} muted={vol.muted} />
          </span>        </button>
      )}

      {bat && (
        <button className={`st-item battery ${batteryState(bat)}`} aria-label={`Batería ${bat.percent}% · ${batteryText(bat)}`} onClick={card("battery")}>
          <span className="st-text">{bat.percent}%</span>
          <BatteryIcon battery={bat} />
        </button>
      )}
    </span>
  );
}
