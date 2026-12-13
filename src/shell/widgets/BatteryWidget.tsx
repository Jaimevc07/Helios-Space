import { useEffect, useState } from "react";
import { api, type DeviceBattery, type SystemStatus } from "../../lib/api";
import { buildRings, ringTone, type Ring, type RingKind } from "../../lib/batteryRings";
import { WidgetFrame } from "./WidgetFrame";

const STATUS_MS = 10_000;
/** Bluetooth devices are slower to query and change less often. */
const DEVICES_MS = 30_000;

/** Ring geometry (SVG units): size, stroke width and radius. */
const SIZE = 60;
const STROKE = 6;
const R = (SIZE - STROKE) / 2;
const C = 2 * Math.PI * R;

/** Battery and Bluetooth device levels, polled. `undefined` while the first answers are on their way. */
function useBatteries() {
  const [battery, setBattery] = useState<SystemStatus["battery"] | undefined>(undefined);
  const [devices, setDevices] = useState<DeviceBattery[]>([]);
  useEffect(() => {
    const status = () => api.systemStatus().then((s) => setBattery(s.battery), () => setBattery(null));
    const devs = () => api.deviceBatteries().then(setDevices, () => {});
    status();
    devs();
    const a = setInterval(status, STATUS_MS);
    const b = setInterval(devs, DEVICES_MS);
    return () => {
      clearInterval(a);
      clearInterval(b);
    };
  }, []);
  return { battery, devices };
}

const icon = { viewBox: "0 0 24 24", width: 26, height: 26, fill: "currentColor" };

function DeviceIcon({ kind }: { kind: RingKind }) {
  switch (kind) {
    case "laptop":
      return (
        <svg {...icon}>
          <path d="M6 5h12a1.5 1.5 0 0 1 1.5 1.5V15h-15V6.5A1.5 1.5 0 0 1 6 5zm.5 2v6.5h11V7z" fillRule="evenodd" />
          <path d="M2.5 16h19a.5.5 0 0 1 .5.5 1.5 1.5 0 0 1-1.5 1.5h-17A1.5 1.5 0 0 1 2 16.5a.5.5 0 0 1 .5-.5z" />
        </svg>
      );
    case "audio":
      return (
        <svg {...icon}>
          <path d="M12 3a8 8 0 0 0-8 8v5a3 3 0 0 0 3 3h1a1 1 0 0 0 1-1v-5a1 1 0 0 0-1-1H6v-1a6 6 0 0 1 12 0v1h-2a1 1 0 0 0-1 1v5a1 1 0 0 0 1 1h1a3 3 0 0 0 3-3v-5a8 8 0 0 0-8-8z" />
        </svg>
      );
    case "mouse":
      return (
        <svg {...icon}>
          <path d="M11 3.05V10H6v-1a6 6 0 0 1 5-5.95zM13 3.05A6 6 0 0 1 18 9v1h-5zM6 12h12v3a6 6 0 0 1-12 0z" />
        </svg>
      );
    case "keyboard":
      return (
        <svg {...icon}>
          <path d="M3.5 6h17A1.5 1.5 0 0 1 22 7.5v9a1.5 1.5 0 0 1-1.5 1.5h-17A1.5 1.5 0 0 1 2 16.5v-9A1.5 1.5 0 0 1 3.5 6zM5 9v2h2V9zm4 0v2h2V9zm4 0v2h2V9zm4 0v2h2V9zM7 14v1.5h10V14z" fillRule="evenodd" />
        </svg>
      );
    case "phone":
      return (
        <svg {...icon}>
          <path d="M8 2h8a2 2 0 0 1 2 2v16a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2zm1.5 2.2a.8.8 0 0 0 0 1.6h5a.8.8 0 0 0 0-1.6z" fillRule="evenodd" />
        </svg>
      );
    case "input":
      return (
        <svg {...icon}>
          <path d="M7.5 7h9a5.5 5.5 0 0 1 5.3 7l-.9 3.2a2.4 2.4 0 0 1-4.2.8L15 16H9l-1.7 2a2.4 2.4 0 0 1-4.2-.8L2.2 14A5.5 5.5 0 0 1 7.5 7zM7 9.5v1.5H5.5v1.5H7V14h1.5v-1.5H10V11H8.5V9.5zm9.5.3a1 1 0 1 0 0 2 1 1 0 0 0 0-2zm-2 2a1 1 0 1 0 0 2 1 1 0 0 0 0-2z" fillRule="evenodd" />
        </svg>
      );
    default:
      return (
        <svg {...icon} fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" strokeLinejoin="round">
          <path d="M7 7l10 10-5 4V3l5 4L7 17" />
        </svg>
      );
  }
}

function BatteryRing({ ring }: { ring: Ring | null }) {
  const pct = ring ? Math.max(0, Math.min(100, ring.percent)) : 0;
  return (
    <div className={`bw-slot ${ring ? ringTone(ring) : "empty"}`} title={ring ? `${ring.name}: ${pct} %` : undefined}>
      <div className="bw-ring">
        <svg viewBox={`0 0 ${SIZE} ${SIZE}`} width={SIZE} height={SIZE}>
          <circle className="bw-track" cx={SIZE / 2} cy={SIZE / 2} r={R} strokeWidth={STROKE} />
          {ring && (
            <circle
              className="bw-arc"
              cx={SIZE / 2}
              cy={SIZE / 2}
              r={R}
              strokeWidth={STROKE}
              strokeDasharray={`${(C * pct) / 100} ${C}`}
              transform={`rotate(-90 ${SIZE / 2} ${SIZE / 2})`}
            />
          )}
        </svg>
        {ring && (
          <span className="bw-icon">
            <DeviceIcon kind={ring.kind} />
          </span>
        )}
        {ring?.charging && (
          <span className="bw-bolt" aria-label="Cargando">
            <svg viewBox="0 0 24 24" width="9" height="9" fill="currentColor">
              <path d="M13 2 4 14h7l-1 8 9-12h-7z" />
            </svg>
          </span>
        )}
      </div>
      <span className="bw-pct">{ring ? `${pct} %` : " "}</span>
    </div>
  );
}

/**
 * Batteries widget for the home screen: the laptop's battery (only on laptops — a desktop PC has none) and the
 * connected Bluetooth devices that report theirs, as rings. Renders nothing when there is nothing to show.
 */
export function BatteryWidget() {
  const { battery, devices } = useBatteries();
  const rings = battery === undefined ? null : buildRings(battery, devices);
  if (!rings) return null;
  return (
    <WidgetFrame className="bw">
      {rings.map((r, i) => (
        <BatteryRing key={r ? `${r.kind}:${r.name}` : `empty-${i}`} ring={r} />
      ))}
    </WidgetFrame>
  );
}
