import { useState } from "react";
import { api } from "../../lib/api";
import { formatWhen } from "../../lib/planner";
import { addTodo, clearDone, removeTodo, toggleTodo } from "../../lib/widgets";
import { TodoCheck } from "../PlannerParts";
import { newId, useTodos } from "../usePlanner";
import { useStored } from "./useStored";
import { WidgetFrame, WidgetHead } from "./WidgetFrame";

const check = { viewBox: "0 0 24 24", width: 15, height: 15, fill: "none", stroke: "currentColor", strokeWidth: 2, strokeLinecap: "round" as const, strokeLinejoin: "round" as const };

/** "Open big" corner icon. */
export const ExpandIcon = () => (
  <svg viewBox="0 0 24 24" width="12" height="12" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round">
    <path d="M14 4h6v6M10 20H4v-6M20 4l-7 7M4 20l7-7" />
  </svg>
);

/**
 * To-do list: Enter adds a task on top, the circle checks it off, × deletes it; "Limpiar" removes the done ones.
 * Clicking a task opens it in the centred panel (full text, date, reminder); ⤢ opens the whole list there.
 */
export function TodoWidget() {
  const [todos, setTodos] = useTodos();
  const [text, setText] = useState("");
  const pending = todos.filter((t) => !t.done).length;
  const doneCount = todos.length - pending;
  const now = Date.now();

  return (
    <WidgetFrame className="wn">
      <WidgetHead
        icon={
          <svg {...check}>
            <circle cx="12" cy="12" r="9" />
            <path d="M8 12.5l2.7 2.7L16 9.8" />
          </svg>
        }
        title="Tareas"
        right={
          <span className="wn-meta">
            {pending ? `${pending} pendiente${pending === 1 ? "" : "s"}` : "Todo listo"}
            {doneCount > 0 && (
              <button className="wn-link" onClick={() => setTodos(clearDone)}>
                Limpiar
              </button>
            )}
            <button className="wn-open" title="Abrir tareas" aria-label="Abrir tareas" onClick={() => api.openPanel("tasks").catch(() => {})}>
              <ExpandIcon />
            </button>
          </span>
        }
      />
      <form
        className="wn-add"
        onSubmit={(e) => {
          e.preventDefault();
          setTodos((l) => addTodo(l, text, newId()));
          setText("");
        }}
      >
        <input value={text} onChange={(e) => setText(e.target.value)} placeholder="Nueva tarea…" maxLength={500} spellCheck={false} />
      </form>
      <ul className="wn-list">
        {todos.map((t) => (
          <li key={t.id} className={t.done ? "done" : ""}>
            <TodoCheck done={t.done} onToggle={() => setTodos((l) => toggleTodo(l, t.id))} />
            <button className="wn-text" title="Abrir" onClick={() => api.openPanel("tasks", t.id).catch(() => {})}>
              {t.text}
            </button>
            {t.date && <small className={`pl-when ${t.time ? "alarm" : ""}`}>{formatWhen(t, now)}</small>}
            <button className="wn-del" aria-label="Borrar" title="Borrar" onClick={() => setTodos((l) => removeTodo(l, t.id))}>
              ×
            </button>
          </li>
        ))}
        {todos.length === 0 && <li className="wn-empty">Sin tareas</li>}
      </ul>
    </WidgetFrame>
  );
}

/** A note pad, saved as you type. */
export function NotesWidget() {
  const [note, setNote] = useStored<string>("helios.notes", "");
  return (
    <WidgetFrame className="wn">
      <WidgetHead
        icon={
          <svg {...check}>
            <path d="M6 3.5h9l3.5 3.5v13.5H6z" />
            <path d="M9 11h6M9 15h6" />
          </svg>
        }
        title="Notas"
        right={<span className="wn-meta">{note.trim() ? `${note.trim().split(/\s+/).length} palabras` : ""}</span>}
      />
      <textarea className="wn-note" value={note} onChange={(e) => setNote(e.target.value)} placeholder="Escribe algo…" spellCheck={false} />
    </WidgetFrame>
  );
}
