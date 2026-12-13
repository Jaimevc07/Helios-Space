import { useState } from "react";
import { api, type SystemStatus, type WifiNetwork } from "../../lib/api";
import { EthernetIcon, NoNetworkIcon, WifiIcon } from "../StatusIcons";
import { Card, ErrorLine, MoreIcon, Spinner, Toggle, errorText, usePoll } from "./common";

const LockIcon = () => (
  <svg viewBox="0 0 24 24" width="12" height="12" fill="none" stroke="currentColor" strokeWidth="2" className="qc-lock">
    <rect x="5" y="11" width="14" height="9" rx="2" />
    <path d="M8 11V8a4 4 0 0 1 8 0v3" />
  </svg>
);

const PlaneIcon = () => (
  <svg viewBox="0 0 24 24" width="14" height="14" fill="currentColor">
    <path d="M21 15.5v-2l-8-5V4a1.5 1.5 0 0 0-3 0v4.5l-8 5v2l8-2.5V18l-2 1.5V21l3.5-1 3.5 1v-1.5L13 18v-5z" />
  </svg>
);

/** Password field with show / hide, and the connect button. */
function PasswordForm({ busy, onSubmit, ssidField = false }: { busy: boolean; onSubmit: (password: string, ssid: string) => void; ssidField?: boolean }) {
  const [password, setPassword] = useState("");
  const [ssid, setSsid] = useState("");
  const [show, setShow] = useState(false);
  return (
    <form
      className="qc-form"
      onSubmit={(e) => {
        e.preventDefault();
        if (!busy) onSubmit(password, ssid.trim());
      }}
    >
      {ssidField && <input className="qc-input" placeholder="Nombre de la red (SSID)" value={ssid} onChange={(e) => setSsid(e.target.value)} autoFocus spellCheck={false} />}
      <span className="qc-pass">
        <input
          className="qc-input"
          type={show ? "text" : "password"}
          placeholder={ssidField ? "Contraseña (vacía si es abierta)" : "Contraseña"}
          value={password}
          onChange={(e) => setPassword(e.target.value)}
          autoFocus={!ssidField}
          spellCheck={false}
        />
        <button type="button" className="qc-eye" title={show ? "Ocultar" : "Mostrar"} onClick={() => setShow((v) => !v)}>
          <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round">
            <path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z" />
            <circle cx="12" cy="12" r="2.8" />
            {show && <path d="M4 4l16 16" />}
          </svg>
        </button>
      </span>
      <button className="qc-btn primary" disabled={busy || (ssidField && !ssid.trim())}>
        {busy ? (
          <>
            <Spinner /> Conectando…
          </>
        ) : (
          "Conectar"
        )}
      </button>
    </form>
  );
}

/**
 * Wi-Fi: radio on/off, airplane mode, the networks around and everything about them without leaving the card —
 * connect (asking the password right in the row for a new network), disconnect, forget, connect automatically,
 * and hidden networks. Only enterprise networks (user + password) still go to Settings.
 */
export function WifiCard() {
  const [radios, refreshRadios] = usePoll(api.radios, { wifi: null, bluetooth: null });
  const [nets, refreshNets] = usePoll(api.wifiNetworks, [] as WifiNetwork[]);
  const [status] = usePoll(api.systemStatus, null as SystemStatus | null);
  const [open, setOpen] = useState<string | null>(null); // row with its password form or actions open
  const [busy, setBusy] = useState<string | null>(null);
  const [rowError, setRowError] = useState<{ ssid: string; text: string } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [hidden, setHidden] = useState(false);
  const [scanning, setScanning] = useState(false);
  const on = radios.wifi ?? false;
  const current = nets.find((n) => n.connected);
  const hasRadio = radios.wifi !== null || radios.bluetooth !== null;
  const airplane = hasRadio && radios.wifi !== true && radios.bluetooth !== true;
  const net = status?.network;

  const refresh = () => {
    refreshRadios();
    refreshNets();
  };
  const setRadio = (v: boolean) => {
    setError(null);
    api.setRadio("wifi", v).catch((e) => setError(errorText(e))).finally(refresh);
  };
  const setAirplane = (v: boolean) => {
    setError(null);
    const kinds = (["wifi", "bluetooth"] as const).filter((k) => radios[k] !== null);
    Promise.all(kinds.map((k) => api.setRadio(k, !v)))
      .catch((e) => setError(errorText(e)))
      .finally(refresh);
  };
  const run = (ssid: string, p: Promise<unknown>, after?: () => void) => {
    setRowError(null);
    setBusy(ssid);
    p.then(
      () => {
        setOpen(null);
        after?.();
      },
      (e) => setRowError({ ssid, text: errorText(e) }),
    ).finally(() => {
      setBusy(null);
      refreshNets();
    });
  };
  const choose = (n: WifiNetwork) => {
    setRowError(null);
    if (n.connected || busy) return setOpen(open === n.ssid ? null : n.ssid);
    if (n.known) return run(n.ssid, api.wifiConnect(n.ssid).then(() => new Promise((r) => setTimeout(r, 2500))));
    if (n.security === "open") return run(n.ssid, api.wifiJoin(n.ssid, null));
    if (n.security === "enterprise" || n.security === "other") {
      return setRowError({ ssid: n.ssid, text: "Esta red pide usuario y contraseña de empresa: conéctate desde Configuración de red." });
    }
    setOpen(open === n.ssid ? null : n.ssid); // personal: ask the password in the row
  };
  const rescan = () => {
    setScanning(true);
    refreshNets();
    setTimeout(() => (refreshNets(), setScanning(false)), 3000);
  };

  return (
    <Card
      icon={on ? <WifiIcon signal={current?.signal ?? 100} connecting={net?.connecting} /> : <NoNetworkIcon />}
      title="Wi-Fi"
      sub={airplane ? "Modo avión" : !on ? "Desactivado" : current ? current.ssid : net?.connecting ? "Conectando…" : "Sin conexión"}
      action={radios.wifi !== null && <Toggle on={on} onChange={setRadio} label="Wi-Fi" />}
      settings={["Configuración de red", "ms-settings:network-wifi"]}
    >
      <div className="qc-chips">
        {hasRadio && (
          <button className={`qc-chip ${airplane ? "on" : ""}`} onClick={() => setAirplane(!airplane)} title="Apaga Wi-Fi y Bluetooth">
            <PlaneIcon /> Modo avión
          </button>
        )}
        {on && (
          <button className="qc-chip" onClick={rescan} disabled={scanning}>
            {scanning ? <Spinner /> : "↻"} Actualizar
          </button>
        )}
        {on && (
          <button className={`qc-chip ${hidden ? "on" : ""}`} onClick={() => setHidden((v) => !v)}>
            + Red oculta
          </button>
        )}
      </div>

      {net?.kind === "ethernet" && (
        <div className="qc-row static active">
          <EthernetIcon />
          <span className="qc-name">Ethernet</span>
          <span className="qc-state">{net.linkMbps ? (net.linkMbps >= 1000 ? `${net.linkMbps / 1000} Gbps` : `${net.linkMbps} Mbps`) : "Conectado"}</span>
        </div>
      )}

      <ErrorLine text={error} />

      {on && hidden && (
        <div className="qc-panel">
          <PasswordForm ssidField busy={busy === "#hidden"} onSubmit={(pw, ssid) => run("#hidden", api.wifiJoin(ssid, pw || null, true), () => setHidden(false))} />
          {rowError?.ssid === "#hidden" && <p className="qc-error">{rowError.text}</p>}
        </div>
      )}

      {on && (
        <ul className="qc-list">
          {nets.length === 0 && <li className="qc-empty">Buscando redes…</li>}
          {nets.slice(0, 10).map((n) => {
            const isOpen = open === n.ssid;
            const isBusy = busy === n.ssid;
            return (
              <li key={n.ssid} className={isOpen ? "open" : ""}>
                <div className={`qc-row ${n.connected ? "active" : ""}`}>
                  <button className="qc-row-main" onClick={() => choose(n)} disabled={!!busy && !isBusy}>
                    <WifiIcon signal={n.signal} connecting={isBusy} />
                    <span className="qc-name">{n.ssid}</span>
                    {n.secured && <LockIcon />}
                    <span className="qc-state">{isBusy ? "Conectando…" : n.connected ? "Conectado" : n.known ? "Guardada" : ""}</span>
                  </button>
                  {(n.known || n.connected) && (
                    <button className="qc-more" title="Opciones" onClick={() => setOpen(isOpen ? null : n.ssid)}>
                      <MoreIcon />
                    </button>
                  )}
                </div>
                {isOpen && !n.known && !n.connected && <PasswordForm busy={isBusy} onSubmit={(pw) => run(n.ssid, api.wifiJoin(n.ssid, pw))} />}
                {isOpen && (n.known || n.connected) && (
                  <div className="qc-actions">
                    {n.connected ? (
                      <button className="qc-btn" onClick={() => run(n.ssid, api.wifiDisconnect())}>
                        Desconectar
                      </button>
                    ) : (
                      <button className="qc-btn" onClick={() => choose({ ...n, connected: false })}>
                        Conectar
                      </button>
                    )}
                    <button className="qc-btn danger" onClick={() => run(n.ssid, api.wifiForget(n.ssid))}>
                      Olvidar
                    </button>
                    {n.auto !== null && (
                      <label className="qc-inline">
                        Automática
                        <Toggle on={n.auto} label="Conectar automáticamente" onChange={(v) => run(n.ssid, api.wifiSetAuto(n.ssid, v), () => setOpen(n.ssid))} />
                      </label>
                    )}
                  </div>
                )}
                {rowError?.ssid === n.ssid && <p className="qc-error">{rowError.text}</p>}
              </li>
            );
          })}
        </ul>
      )}
    </Card>
  );
}
