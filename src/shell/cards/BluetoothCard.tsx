import { useState } from "react";
import { api, type BtDevice, type BtFound } from "../../lib/api";
import { BluetoothIcon } from "../StatusIcons";
import { Card, ErrorLine, MoreIcon, Spinner, Toggle, errorText, usePoll } from "./common";

const BT_KIND: Record<BtDevice["kind"], string> = {
  audio: "M4 13a8 8 0 0 1 16 0v4a2 2 0 0 1-2 2h-1v-6h3M4 13v4a2 2 0 0 0 2 2h1v-6H4",
  input: "M8 3h8a3 3 0 0 1 3 3v12a3 3 0 0 1-3 3H8a3 3 0 0 1-3-3V6a3 3 0 0 1 3-3zM12 7v4",
  phone: "M8 2h8a2 2 0 0 1 2 2v16a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2zM11 18h2",
  computer: "M4 5h16v10H4zM2 19h20",
  other: "M12 3v18M7 7l10 10-5 4V3l5 4L7 17",
};

export function KindIcon({ kind }: { kind: BtDevice["kind"] }) {
  return (
    <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
      <path d={BT_KIND[kind]} />
    </svg>
  );
}

function BatteryChip({ percent }: { percent: number }) {
  return (
    <span className={`qc-bat ${percent <= 20 ? "low" : ""}`} title={`Batería ${percent} %`}>
      <span style={{ width: `${percent}%` }} />
      <b>{percent}%</b>
    </span>
  );
}

type Busy = { name: string; text: string };

/** Find nearby devices and pair one, inside the card. */
function AddDevice({ onPaired }: { onPaired: () => void }) {
  const [state, setState] = useState<"idle" | "scanning" | "done">("idle");
  const [found, setFound] = useState<BtFound[]>([]);
  const [pairing, setPairing] = useState<string | null>(null);
  const [error, setError] = useState<{ id: string; text: string } | null>(null);
  const scan = () => {
    setState("scanning");
    setError(null);
    api.btScan().then(
      (list) => (setFound(list), setState("done")),
      () => setState("done"),
    );
  };
  const pair = (d: BtFound) => {
    setPairing(d.id);
    setError(null);
    api
      .btPair(d.id)
      .then(
        () => (setFound((l) => l.filter((x) => x.id !== d.id)), onPaired()),
        (e) => setError({ id: d.id, text: errorText(e) }),
      )
      .finally(() => setPairing(null));
  };

  if (state === "idle") {
    return (
      <button className="qc-btn wide" onClick={scan}>
        + Agregar dispositivo
      </button>
    );
  }
  return (
    <div className="qc-panel">
      <div className="qc-panel-head">
        <b>Dispositivos cerca</b>
        {state === "scanning" ? (
          <small>
            <Spinner /> Buscando… pon el dispositivo en modo de emparejamiento
          </small>
        ) : (
          <button className="qc-link" onClick={scan}>
            Buscar otra vez
          </button>
        )}
      </div>
      {state === "done" && found.length === 0 && <p className="qc-empty">No se encontró nada. ¿Está en modo de emparejamiento?</p>}
      <ul className="qc-list">
        {found.map((d) => (
          <li key={d.id}>
            <div className="qc-row">
              <KindIcon kind={d.kind} />
              <span className="qc-name">{d.name}</span>
              <button className="qc-btn small" disabled={!!pairing} onClick={() => pair(d)}>
                {pairing === d.id ? (
                  <>
                    <Spinner /> Emparejando…
                  </>
                ) : (
                  "Emparejar"
                )}
              </button>
            </div>
            {error?.id === d.id && <p className="qc-error">{error.text}</p>}
          </li>
        ))}
      </ul>
    </div>
  );
}

/**
 * Bluetooth: radio on/off and the paired devices, acted on right here. Audio devices (headphones, speakers)
 * connect / disconnect with a tap; others connect from the device itself. Each shows its battery when it reports
 * it. "…" forgets a device; "Agregar dispositivo" finds and pairs new ones.
 */
export function BluetoothCard() {
  const [radios, refreshRadios] = usePoll(api.radios, { wifi: null, bluetooth: null });
  const [devices, refreshDevices] = usePoll(api.bluetoothDevices, [] as BtDevice[], 3000);
  const [busy, setBusy] = useState<Busy | null>(null);
  const [open, setOpen] = useState<string | null>(null);
  const [rowError, setRowError] = useState<{ name: string; text: string } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const on = radios.bluetooth ?? false;
  const connected = devices.filter((d) => d.connected).length;

  const setRadio = (v: boolean) => {
    setError(null);
    api.setRadio("bluetooth", v).catch((e) => setError(errorText(e))).finally(refreshRadios);
  };
  const act = (d: BtDevice, text: string, p: Promise<unknown>) => {
    setRowError(null);
    setBusy({ name: d.name, text });
    p.then(
      () => setOpen(null),
      (e) => setRowError({ name: d.name, text: errorText(e) }),
    ).finally(() => {
      // Windows takes a moment to report the new state.
      setTimeout(() => (refreshDevices(), setBusy(null)), 1500);
    });
  };
  const tap = (d: BtDevice) => {
    if (busy) return;
    if (d.audio) act(d, d.connected ? "Desconectando…" : "Conectando…", api.btAudioConnect(d.name, !d.connected));
    else setOpen(open === d.name ? null : d.name);
  };

  return (
    <Card
      icon={<BluetoothIcon on={on} />}
      title="Bluetooth"
      sub={radios.bluetooth === null ? "No disponible" : on ? (connected ? `${connected} conectado${connected === 1 ? "" : "s"}` : "Nada conectado") : "Desactivado"}
      action={radios.bluetooth !== null && <Toggle on={on} onChange={setRadio} label="Bluetooth" />}
      settings={["Configuración de Bluetooth", "ms-settings:bluetooth"]}
    >
      <ErrorLine text={error} />
      {on && (
        <>
          <ul className="qc-list">
            {devices.length === 0 && <li className="qc-empty">No hay dispositivos emparejados</li>}
            {devices.map((d) => {
              const isBusy = busy?.name === d.name;
              const isOpen = open === d.name;
              return (
                <li key={d.address || d.name} className={isOpen ? "open" : ""}>
                  <div className={`qc-row ${d.connected ? "active" : ""}`}>
                    <button className="qc-row-main" onClick={() => tap(d)} disabled={!!busy && !isBusy} title={d.audio ? (d.connected ? "Desconectar" : "Conectar") : undefined}>
                      <KindIcon kind={d.kind} />
                      <span className="qc-name">{d.name}</span>
                      {d.battery !== null && <BatteryChip percent={d.battery} />}
                      <span className="qc-state">
                        {isBusy ? (
                          <>
                            <Spinner /> {busy.text}
                          </>
                        ) : d.connected ? (
                          "Conectado"
                        ) : d.audio ? (
                          "Conectar"
                        ) : (
                          "Emparejado"
                        )}
                      </span>
                    </button>
                    <button className="qc-more" title="Opciones" onClick={() => setOpen(isOpen ? null : d.name)}>
                      <MoreIcon />
                    </button>
                  </div>
                  {isOpen && (
                    <div className="qc-actions">
                      {!d.audio && <span className="qc-note">{d.connected ? "Conectado. Se desconecta al apagarlo." : "Enciéndelo para que se conecte."}</span>}
                      {d.audio && (
                        <button className="qc-btn" onClick={() => tap(d)} disabled={!!busy}>
                          {d.connected ? "Desconectar" : "Conectar"}
                        </button>
                      )}
                      <button className="qc-btn danger" disabled={!!busy || !d.address} onClick={() => act(d, "Olvidando…", api.btForget(d.address))}>
                        Olvidar
                      </button>
                    </div>
                  )}
                  {rowError?.name === d.name && <p className="qc-error">{rowError.text}</p>}
                </li>
              );
            })}
          </ul>
          <AddDevice onPaired={refreshDevices} />
        </>
      )}
    </Card>
  );
}
