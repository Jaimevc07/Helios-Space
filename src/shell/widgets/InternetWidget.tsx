import { useEffect, useRef, useState } from "react";
import { api, type SystemStatus } from "../../lib/api";
import { formatRate } from "../../lib/widgets";
import { EthernetIcon, NoNetworkIcon, WifiIcon } from "../StatusIcons";
import { usePolled } from "./ControlWidgets";
import { WidgetFrame, WidgetHead } from "./WidgetFrame";

const SPEED_MS = 2000;
/** Readings kept for the download sparkline. */
const HISTORY = 30;

/** Download / upload speed from two readings of the adapters' byte counters, plus recent download history. */
function useSpeed() {
  const last = useRef<{ rx: number; tx: number; t: number } | null>(null);
  const [speed, setSpeed] = useState<{ down: number; up: number; history: number[] } | null>(null);
  useEffect(() => {
    const read = () =>
      api.netCounters().then((c) => {
        const t = performance.now();
        const prev = last.current;
        last.current = { ...c, t };
        if (!prev) return;
        const dt = (t - prev.t) / 1000;
        const down = Math.max(0, (c.rx - prev.rx) / dt);
        const up = Math.max(0, (c.tx - prev.tx) / dt);
        setSpeed((s) => ({ down, up, history: [...(s?.history ?? []), down].slice(-HISTORY) }));
      }, () => {});
    read();
    const id = setInterval(read, SPEED_MS);
    return () => clearInterval(id);
  }, []);
  return speed;
}

function Sparkline({ values }: { values: number[] }) {
  if (values.length < 2) return null;
  const max = Math.max(...values, 1);
  const w = 100;
  const h = 30;
  const pts = values.map((v, i) => `${(i / (HISTORY - 1)) * w},${h - (v / max) * (h - 2) - 1}`);
  const offset = (HISTORY - values.length) * (w / (HISTORY - 1));
  return (
    <svg className="wi-spark" viewBox={`0 0 ${w} ${h}`} preserveAspectRatio="none" aria-hidden>
      <g transform={`translate(${offset} 0)`}>
        <polygon points={`0,${h} ${pts.join(" ")} ${((values.length - 1) / (HISTORY - 1)) * w},${h}`} className="wi-spark-area" />
        <polyline points={pts.join(" ")} className="wi-spark-line" />
      </g>
    </svg>
  );
}

/** Connection (Wi-Fi name and signal, Ethernet, or none) and live download / upload speed. Click: network settings. */
export function InternetWidget() {
  const [status] = usePolled<SystemStatus>(api.systemStatus, 3000);
  const speed = useSpeed();
  const net = status?.network;
  if (!net) return null;

  const icon = net.kind === "wifi" ? <WifiIcon signal={net.signal ?? 0} /> : net.kind === "ethernet" ? <EthernetIcon /> : <NoNetworkIcon />;
  const name = net.kind === "wifi" ? (net.name ?? "Wi-Fi") : net.kind === "ethernet" ? "Ethernet" : "Sin conexión";

  return (
    <WidgetFrame className="wi">
      <button className="wi-body" title="Configuración de red" onClick={() => api.launch("ms-settings:network-status").catch(() => {})}>
        <WidgetHead icon={icon} title="Internet" right={net.kind === "wifi" && <span className="wi-signal">{net.signal ?? 0}%</span>} />
        <span className={`wi-name ${net.kind === "none" ? "off" : ""}`}>{name}</span>
        <span className="wi-rate">
          <b>↓</b> {speed ? formatRate(speed.down) : "—"}
        </span>
        <span className="wi-rate up">
          <b>↑</b> {speed ? formatRate(speed.up) : "—"}
        </span>
        <Sparkline values={speed?.history ?? []} />
      </button>
    </WidgetFrame>
  );
}
