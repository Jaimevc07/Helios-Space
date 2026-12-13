import { useCallback, useEffect, useState, type ReactNode } from "react";
import { api } from "../../lib/api";

const POLL_MS = 2000;

/** Polls `load` every 2 s (or `ms`) while mounted (the card is open). */
export function usePoll<T>(load: () => Promise<T>, initial: T, ms = POLL_MS): [T, () => void] {
  const [value, setValue] = useState<T>(initial);
  const refresh = useCallback(() => {
    load().then(setValue, () => {});
  }, [load]);
  useEffect(() => {
    refresh();
    const id = setInterval(refresh, ms);
    return () => clearInterval(id);
  }, [refresh, ms]);
  return [value, refresh];
}

export function Toggle({ on, disabled, onChange, label }: { on: boolean; disabled?: boolean; onChange: (on: boolean) => void; label?: string }) {
  return (
    <button className={`toggle ${on ? "on" : ""}`} disabled={disabled} onClick={() => onChange(!on)} role="switch" aria-checked={on} aria-label={label}>
      <span />
    </button>
  );
}

export function Spinner() {
  return <span className="spin" aria-hidden />;
}

/**
 * A quick settings card: icon, title, subtitle, a header action (usually a toggle), content, and — optionally — the
 * link to the matching Windows Settings page as its footer (the only way a card ever opens Settings).
 */
export function Card({ icon, title, sub, action, children, settings }: { icon: ReactNode; title: string; sub?: string; action?: ReactNode; children?: ReactNode; settings?: [string, string] }) {
  return (
    <div className="qc">
      <header className="qc-head">
        <span className="qc-icon">{icon}</span>
        <span className="qc-title">
          <b>{title}</b>
          {sub && <small key={sub} className="qc-sub">{sub}</small>}
        </span>
        {action}
      </header>
      {children}
      {settings && (
        <button className="qc-foot" onClick={() => api.launch(settings[1]).then(() => api.closeFlyout())}>
          {settings[0]}
          <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round"><path d="M9 6l6 6-6 6" /></svg>
        </button>
      )}
    </div>
  );
}

export function ErrorLine({ text }: { text: string | null }) {
  return text ? <p className="qc-error">{text}</p> : null;
}

/** Errors from Rust come as plain strings; anything else, as its message. */
export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : String(e);
}

export const MoreIcon = () => (
  <svg viewBox="0 0 24 24" width="15" height="15" fill="currentColor">
    <circle cx="5.5" cy="12" r="1.7" />
    <circle cx="12" cy="12" r="1.7" />
    <circle cx="18.5" cy="12" r="1.7" />
  </svg>
);
