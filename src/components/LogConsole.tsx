import { useEffect, useRef } from "react";
import type { LogLine } from "../api";
import { useTranslation } from "../i18n";
import GameLoadPanel from "./GameLoadPanel";

export default function LogConsole({ lines, onClear, running }: { lines: LogLine[]; onClear: () => void; running: boolean }) {
  const { t } = useTranslation();
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const el = ref.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [lines]);

  return (
    <section className="console-view">
      <div className="console-head">
        <h1>{t("console.title")}</h1>
        <button className="ghost" onClick={onClear}>
          {t("console.clear")}
        </button>
      </div>
      <GameLoadPanel running={running} />
      <div className="log" ref={ref}>
        {lines.length === 0 && <span className="muted">{t("console.empty")}</span>}
        {lines.map((l, i) => (
          <div key={i} className={`line ${l.source}`}>
            {l.message}
          </div>
        ))}
      </div>
    </section>
  );
}
