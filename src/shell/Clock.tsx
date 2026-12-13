import { useEffect, useState } from "react";

const dateFmt = new Intl.DateTimeFormat("es-CO", { weekday: "short", day: "numeric", month: "short" });
const timeFmt = new Intl.DateTimeFormat("es-CO", { hour: "numeric", minute: "2-digit" });

const capitalize = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

export function Clock() {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const id = setInterval(() => setNow(new Date()), 15_000);
    return () => clearInterval(id);
  }, []);
  return (
    <span className="clock">
      <span className="clock-date">{capitalize(dateFmt.format(now))}</span>
      <span>{timeFmt.format(now)}</span>
    </span>
  );
}
