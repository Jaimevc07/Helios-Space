import { useEffect, useLayoutEffect, useMemo, useRef, useState, type DragEvent, type MouseEvent, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, type DockApp, type Running, type RunningApp } from "../lib/api";
import { applyOrder, loadOrder, moveTo, saveOrder } from "../lib/dockOrder";
import { clickAction, dockLabel } from "../lib/taskSwitch";
import { ShellIcon } from "./ShellIcon";
import { WallGlass } from "./WallGlass";

const ICON = 42;
const DRAG_TYPE = "application/x-helios-dock";
const POLL_MS = 1000;

/** Fixed system items at the right end of the dock. */
const SYSTEM = [
  {
    id: "settings",
    name: "Configuración",
    launch: "ms-settings:",
    icon: "shell:AppsFolder\\windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel",
    /** Running-app key of its window, so it is not shown twice (see RunningApp.exe). */
    running: "aumid:windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel",
  },
  { id: "recycle", name: "Papelera", launch: "shell:RecycleBinFolder", icon: "::{645FF040-5081-101B-9F08-00AA002F954E}", running: null },
];

interface ItemProps {
  label: string;
  active?: boolean;
  /** Open windows: one dot each under the icon (up to 3), like the macOS / Windows indicators. */
  windows?: number;
  /** Its window is the one in front right now. */
  front?: boolean;
  dragging?: boolean;
  onClick: () => void;
  drag?: {
    onDragStart: (e: DragEvent) => void;
    onDragOver: (e: DragEvent) => void;
    onDragEnd: () => void;
  };
  /** Hover / right-click: the list of its windows. */
  peek?: {
    onMouseEnter: (e: MouseEvent<HTMLElement>) => void;
    onMouseLeave: () => void;
    onContextMenu: (e: MouseEvent<HTMLElement>) => void;
  };
  children: ReactNode;
}

function DockItem({ label, active, windows = 0, front, dragging, onClick, drag, peek, children }: ItemProps) {
  const [bounce, setBounce] = useState(false);
  return (
    <button
      className={`dock-item ${active ? "on" : ""} ${front ? "front" : ""} ${bounce ? "bounce" : ""} ${dragging ? "dragging" : ""}`}
      draggable={!!drag}
      onClick={() => {
        setBounce(true);
        onClick();
      }}
      onAnimationEnd={() => setBounce(false)}
      {...drag}
      {...peek}
    >
      <span className="dock-tip">{label}</span>
      {children}
      {active && (
        <span className="dock-dots" aria-hidden>
          {Array.from({ length: Math.min(3, Math.max(1, windows)) }, (_, i) => (
            <i key={i} />
          ))}
        </span>
      )}
    </button>
  );
}

/** Open windows, refreshed every second (and when Helios regains focus). */
function useRunning(): Running {
  const [running, setRunning] = useState<Running>({ apps: [], foreground: 0 });
  useEffect(() => {
    let alive = true;
    const tick = () => api.runningApps().then((r) => alive && setRunning(r), () => {});
    tick();
    const id = setInterval(tick, POLL_MS);
    window.addEventListener("focus", tick);
    return () => {
      alive = false;
      clearInterval(id);
      window.removeEventListener("focus", tick);
    };
  }, []);
  return running;
}

/** `glass`: in its own window over the desktop (frosted glass of the wallpaper behind it). */
export function Dock({ glass = false }: { glass?: boolean }) {
  const [apps, setApps] = useState<DockApp[]>([]);
  const [order, setOrder] = useState<string[]>([]);
  const [dragging, setDragging] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const running = useRunning();
  // Which window was in front *before* the click (clicking the dock makes Helios the foreground).
  const lastForeground = useRef(0);
  lastForeground.current = running.foreground;

  useEffect(() => {
    api
      .pinnedApps()
      .then((list) => {
        setApps(list);
        setOrder(applyOrder(list.map((a) => a.id), loadOrder()));
      })
      .catch(() => {});
  }, []);

  useEffect(() => {
    if (!error) return;
    const id = setTimeout(() => setError(null), 4000);
    return () => clearTimeout(id);
  }, [error]);

  const byId = useMemo(() => new Map(apps.map((a) => [a.id, a])), [apps]);
  const runningByExe = useMemo(() => new Map(running.apps.map((r) => [r.exe, r])), [running]);
  const pinnedExes = useMemo(() => new Set(apps.map((a) => a.exe).filter(Boolean)), [apps]);
  // Open programs that are not pinned show up after the pinned ones, like on the taskbar.
  const systemKeys = useMemo(() => new Set(SYSTEM.map((s) => s.running).filter(Boolean)), []);
  const extras = useMemo(
    () => running.apps.filter((r) => !pinnedExes.has(r.exe) && !systemKeys.has(r.exe)),
    [running, pinnedExes, systemKeys],
  );

  const fail = (e: unknown) => setError(String(e));

  const activate = (r: RunningApp | undefined, launchTarget: string | null) => {
    const action = clickAction(r, lastForeground.current);
    if (action.kind === "launch") {
      if (launchTarget) api.launch(launchTarget).catch(fail);
    } else if (action.kind === "focus") api.focusWindow(action.hwnd).catch(fail);
    else api.minimizeWindow(action.hwnd).catch(fail);
  };

  const isFront = (r: RunningApp | undefined) => !!r?.windows.some((w) => w.hwnd === running.foreground);

  // The list of an app's windows above its icon: after a short hover when it has several, or on right-click.
  const [menu, setMenu] = useState<{ key: string; x: number; name: string; icon: string } | null>(null);
  const timers = useRef<{ open?: number; close?: number }>({});
  const navRef = useRef<HTMLElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const stopTimers = () => {
    clearTimeout(timers.current.open);
    clearTimeout(timers.current.close);
  };
  const closeSoon = () => {
    clearTimeout(timers.current.close);
    timers.current.close = window.setTimeout(() => setMenu(null), 300);
  };
  const peekFor = (key: string | null | undefined, name: string, icon: string): ItemProps["peek"] => ({
    onMouseEnter: (e) => {
      stopTimers();
      const r = key ? runningByExe.get(key) : undefined;
      const count = r?.windows.length ?? 0;
      const at = { key: key ?? "", x: e.currentTarget.offsetLeft + e.currentTarget.offsetWidth / 2, name, icon };
      if (menu) {
        // Already browsing: move straight to this icon's list (or close it, if it has no windows).
        if (count) setMenu(at);
        else closeSoon();
      } else if (count >= 2) {
        timers.current.open = window.setTimeout(() => setMenu(at), 450);
      }
    },
    onMouseLeave: () => {
      clearTimeout(timers.current.open);
      closeSoon();
    },
    onContextMenu: (e) => {
      e.preventDefault();
      if (!key || !runningByExe.get(key)?.windows.length) return;
      stopTimers();
      setMenu({ key, x: e.currentTarget.offsetLeft + e.currentTarget.offsetWidth / 2, name, icon });
    },
  });
  const menuApp = menu ? runningByExe.get(menu.key) : undefined;
  const menuWindows = menuApp?.windows ?? [];

  // Its windows all closed meanwhile → close the list.
  useEffect(() => {
    if (menu && !menuWindows.length) setMenu(null);
  }, [menu, menuWindows.length]);

  // The dock window is click-through outside the dock: tell Rust where the list is (down to the dock, so the
  // mouse can travel from the icon to it), and close it when the mouse leaves for good.
  useLayoutEffect(() => {
    const el = menuRef.current;
    const nav = navRef.current;
    if (!menu || !el || !nav) {
      api.dockMenuHit(null).catch(() => {});
      return;
    }
    const r = el.getBoundingClientRect();
    const dockTop = nav.getBoundingClientRect().top;
    api.dockMenuHit([r.left - 6, r.top - 6, r.width + 12, dockTop - r.top + 12]).catch(() => {});
  }, [menu, menuWindows.length]);
  useEffect(() => {
    const un = listen<boolean>("dock-over", (e) => !e.payload && setMenu(null));
    return () => {
      void un.then((f) => f());
      stopTimers();
    };
  }, []);
  const click = (f: () => void) => () => {
    stopTimers();
    setMenu(null);
    f();
  };

  // Drag to reorder: the list rearranges live while hovering, and is saved on drop.
  const dragFor = (id: string): ItemProps["drag"] => ({
    onDragStart: (e) => {
      e.dataTransfer.setData(DRAG_TYPE, id);
      e.dataTransfer.effectAllowed = "move";
      setDragging(id);
    },
    onDragOver: (e) => {
      if (!dragging) return;
      e.preventDefault();
      e.dataTransfer.dropEffect = "move";
      setOrder((o) => moveTo(o, dragging, id));
    },
    onDragEnd: () => {
      setDragging(null);
      setOrder((o) => {
        saveOrder(o);
        return o;
      });
    },
  });

  return (
    <nav ref={navRef} className={`dock ${menu ? "menu-open" : ""}`} onDragOver={(e) => dragging && e.preventDefault()}>
      {glass && <WallGlass tone="dark" />}
      {menu && menuWindows.length > 0 && (
        <div ref={menuRef} className="dock-menu" style={{ left: menu.x }} onMouseEnter={stopTimers} onMouseLeave={closeSoon}>
          <div className="dock-menu-head">
            <ShellIcon target={menu.icon} size={16} />
            <b>{menu.name}</b>
            <small>
              {menuWindows.length} ventana{menuWindows.length === 1 ? "" : "s"}
            </small>
          </div>
          {menuWindows.map((w) => (
            <button
              key={w.hwnd}
              className={`dock-menu-row ${w.hwnd === running.foreground ? "front" : ""} ${w.minimized ? "min" : ""}`}
              title={w.title}
              onClick={click(() => api.focusWindow(w.hwnd).catch(fail))}
            >
              <span>{w.title || menu.name}</span>
              {w.minimized && <small>minimizada</small>}
            </button>
          ))}
        </div>
      )}
      {error && <div className="dock-error">{error}</div>}

      {order.map((id) => {
        const a = byId.get(id);
        if (!a) return null;
        const r = a.exe ? runningByExe.get(a.exe) : undefined;
        return (
          <DockItem
            key={id}
            label={dockLabel(a.name, r)}
            active={!!r?.windows.length}
            windows={r?.windows.length}
            front={isFront(r)}
            dragging={dragging === id}
            onClick={click(() => activate(r, a.target))}
            peek={peekFor(a.exe, a.name, a.target)}
            drag={dragFor(id)}
          >
            <ShellIcon target={a.target} size={ICON} />
          </DockItem>
        );
      })}

      {extras.map((r) => (
        <DockItem key={r.exe} label={r.windows.length > 1 ? dockLabel(r.name, r) : r.windows[0]?.title || r.name} active windows={r.windows.length} front={isFront(r)} onClick={click(() => activate(r, null))} peek={peekFor(r.exe, r.name, r.icon)}>
          <ShellIcon target={r.icon} size={ICON} />
        </DockItem>
      ))}

      <span className="dock-sep" />

      {SYSTEM.map((s) => {
        const r = s.running ? runningByExe.get(s.running) : undefined;
        return (
          <DockItem key={s.id} label={s.name} active={!!r?.windows.length} windows={r?.windows.length} front={isFront(r)} onClick={click(() => activate(r, s.launch))} peek={peekFor(s.running, s.name, s.icon)}>
            <ShellIcon target={s.icon} size={ICON} />
          </DockItem>
        );
      })}
    </nav>
  );
}
