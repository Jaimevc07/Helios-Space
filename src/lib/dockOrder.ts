const KEY = "helios.dock.order";

/** `ids` sorted by the saved order; ids not saved yet (newly pinned apps) go at the end. */
export function applyOrder(ids: string[], saved: string[] | null): string[] {
  if (!saved) return ids;
  const present = new Set(ids);
  const known = saved.filter((id) => present.has(id));
  const seen = new Set(known);
  return [...known, ...ids.filter((id) => !seen.has(id))];
}

/** Move `id` to where `over` is (the classic drag-to-reorder step). Returns the same array if nothing changes. */
export function moveTo(list: string[], id: string, over: string): string[] {
  const from = list.indexOf(id);
  const to = list.indexOf(over);
  if (from < 0 || to < 0 || from === to) return list;
  const next = [...list];
  next.splice(from, 1);
  next.splice(to, 0, id);
  return next;
}

export function loadOrder(): string[] | null {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? "null");
    return Array.isArray(v) ? v : null;
  } catch {
    return null;
  }
}

export function saveOrder(order: string[]) {
  localStorage.setItem(KEY, JSON.stringify(order));
}
