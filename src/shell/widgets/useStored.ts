import { useCallback, useEffect, useState } from "react";

const LOCAL = "helios-stored";

/** Read a stored value (JSON in localStorage). */
export function readStored<T>(key: string, initial: T): T {
  try {
    const raw = localStorage.getItem(key);
    return raw === null ? initial : (JSON.parse(raw) as T);
  } catch {
    return initial;
  }
}

/**
 * Write a stored value. Other windows hear it through the "storage" event; this window's own `useStored` hooks
 * through a local event (the browser doesn't send "storage" to the window that wrote).
 */
export function writeStored<T>(key: string, value: T) {
  localStorage.setItem(key, JSON.stringify(value));
  window.dispatchEvent(new CustomEvent(LOCAL, { detail: key }));
}

/**
 * State kept in localStorage under `key`, shared live between Helios windows (desktop widgets, the panel, the
 * calendar card and the main window see the same tasks, notes and timer).
 */
export function useStored<T>(key: string, initial: T): [T, (next: T | ((prev: T) => T)) => void] {
  const read = useCallback(
    () => readStored(key, initial),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [key],
  );
  const [value, setValue] = useState<T>(read);

  useEffect(() => {
    const onStorage = (e: StorageEvent) => e.key === key && setValue(read());
    const onLocal = (e: Event) => (e as CustomEvent<string>).detail === key && setValue(read());
    window.addEventListener("storage", onStorage);
    window.addEventListener(LOCAL, onLocal);
    return () => {
      window.removeEventListener("storage", onStorage);
      window.removeEventListener(LOCAL, onLocal);
    };
  }, [key, read]);

  const set = useCallback(
    (next: T | ((prev: T) => T)) => {
      // Always from what is stored now: another window may have changed it a moment ago.
      const prev = read();
      const v = typeof next === "function" ? (next as (p: T) => T)(prev) : next;
      setValue(v);
      writeStored(key, v);
    },
    [key, read],
  );
  return [value, set];
}
