// Helios updates from GitHub Releases (tauri-plugin-updater), as in Celeste. The release workflow signs each
// version; installed copies check latest.json, download the NSIS installer, run it (passive) and restart.
import { useSyncExternalStore } from "react";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { getVersion } from "@tauri-apps/api/app";

export type UpdateState =
  | { phase: "idle" }
  | { phase: "checking" }
  | { phase: "latest" }
  | { phase: "available"; version: string }
  | { phase: "downloading"; version: string; done: number; total?: number }
  | { phase: "ready"; version: string }
  | { phase: "error"; message: string };

let state: UpdateState = { phase: "idle" };
let pending: Update | null = null;
let current = "";
const subs = new Set<() => void>();
const set = (s: UpdateState) => {
  state = s;
  subs.forEach((f) => f());
};

getVersion().then((v) => {
  current = v;
  subs.forEach((f) => f());
}, () => {});

/** Errors in Spanish, with what they mean for the user. */
function message(e: unknown): string {
  const msg = String((e as { message?: string })?.message ?? e);
  if (/404|Not Found|valid release JSON/i.test(msg)) return "Todavía no hay una versión publicada con actualizaciones.";
  if (/network|dns|connect|timed? ?out/i.test(msg)) return "Sin conexión con GitHub. Revisa tu internet.";
  return msg;
}

export async function checkForUpdate(): Promise<UpdateState> {
  if (state.phase === "checking" || state.phase === "downloading") return state;
  set({ phase: "checking" });
  try {
    pending = await check();
    set(pending ? { phase: "available", version: pending.version } : { phase: "latest" });
  } catch (e) {
    set({ phase: "error", message: message(e) });
  }
  return state;
}

/** Download, install (the installer runs in passive mode) and restart Helios. */
export async function installUpdate() {
  if (!pending) return;
  const version = pending.version;
  let done = 0;
  let total: number | undefined;
  set({ phase: "downloading", version, done });
  try {
    await pending.downloadAndInstall((ev) => {
      if (ev.event === "Started") total = ev.data.contentLength ?? undefined;
      else if (ev.event === "Progress") {
        done += ev.data.chunkLength;
        set({ phase: "downloading", version, done, total });
      }
    });
    set({ phase: "ready", version });
    await relaunch();
  } catch (e) {
    set({ phase: "error", message: message(e) });
  }
}

const subscribe = (f: () => void) => {
  subs.add(f);
  return () => void subs.delete(f);
};
export const useUpdate = () => useSyncExternalStore(subscribe, () => state);
export const useCurrentVersion = () => useSyncExternalStore(subscribe, () => current);
