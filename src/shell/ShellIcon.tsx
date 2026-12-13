import { useEffect, useState } from "react";
import { api } from "../lib/api";

const cache = new Map<string, Promise<string>>();

function iconFor(target: string, px: number, thumb: boolean): Promise<string> {
  const key = `${target}|${px}|${thumb}`;
  let p = cache.get(key);
  if (!p) {
    p = api.shellIcon(target, px, thumb);
    p.catch(() => cache.delete(key)); // retry next time
    cache.set(key, p);
  }
  return p;
}

/**
 * The real Windows icon of a shortcut, program, folder or shell item.
 * With `thumb`, the content preview when there is one (photos, videos, PDFs…).
 */
export function ShellIcon({ target, size, thumb = false }: { target: string; size: number; thumb?: boolean }) {
  // Ask for 2× the display size (sharp on high-DPI screens), in a few fixed steps so the cache is shared.
  const px = size <= 16 ? 32 : size <= 48 ? 96 : 192;
  const [src, setSrc] = useState<string | null>(null);
  useEffect(() => {
    let alive = true;
    setSrc(null);
    iconFor(target, px, thumb).then((s) => alive && setSrc(s), () => {});
    return () => {
      alive = false;
    };
  }, [target, px, thumb]);
  return src ? (
    <img className="shell-icon" src={src} style={{ width: size, height: size }} alt="" draggable={false} />
  ) : (
    <span className="icon-ph" style={{ width: size, height: size }} />
  );
}
