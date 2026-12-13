import type { RunningApp } from "./api";

export type ClickAction = { kind: "launch" } | { kind: "focus"; hwnd: number } | { kind: "minimize"; hwnd: number };

/**
 * What a click on a dock icon does, like the Windows taskbar:
 * not running → launch · running in the back → bring its latest window ·
 * already in front → minimize it (one window) or cycle to the next one (several).
 */
export function clickAction(app: RunningApp | undefined, foreground: number): ClickAction {
  const wins = app?.windows ?? [];
  if (!wins.length) return { kind: "launch" };
  const inFront = wins.some((w) => w.hwnd === foreground);
  if (!inFront) return { kind: "focus", hwnd: wins[0].hwnd };
  if (wins.length === 1) return { kind: "minimize", hwnd: wins[0].hwnd };
  // Windows are top-most first: focusing the bottom-most one cycles through all of them.
  return { kind: "focus", hwnd: wins[wins.length - 1].hwnd };
}

/** Dock tooltip: the name, plus the window's title — or how many windows, when there are several. */
export function dockLabel(name: string, app: RunningApp | undefined): string {
  const wins = app?.windows ?? [];
  if (!wins.length) return name;
  if (wins.length === 1) return wins[0].title ? `${name} — ${wins[0].title}` : name;
  return `${name} — ${wins.length} ventanas`;
}
