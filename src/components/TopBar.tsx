import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import type { Progress } from "../api";
import { useTranslation } from "../i18n";

export type Phase = "idle" | "installing" | "running";
export type ProgressView = Progress & { speed: number };

function fmtSpeed(bps: number) {
  if (bps <= 0) return "";
  return bps >= 1024 * 1024 ? `${(bps / 1024 / 1024).toFixed(1)} MB/s` : `${Math.round(bps / 1024)} KB/s`;
}

export default function TopBar({
  phase,
  progress,
}: {
  phase: Phase;
  progress: ProgressView | null;
}) {
  const { t } = useTranslation();
  const pct =
    progress && progress.bytesTotal > 0
      ? Math.round((progress.bytesDone / progress.bytesTotal) * 100)
      : progress && progress.total > 0
        ? Math.round((progress.done / progress.total) * 100)
        : 0;

  // Stan „Gotowy / Gra działa” trafia do paska tytułu; osobny pasek pojawia się tylko podczas instalacji.
  const [slot, setSlot] = useState<HTMLElement | null>(null);
  useEffect(() => setSlot(document.getElementById("titlebar-status")), []);

  if (phase !== "installing") {
    const pill = (
      <div className="status-pill" role="status">
        <span className={`led ${phase === "running" ? "on" : ""}`} />
        {phase === "running" ? t("top.running") : t("top.ready")}
      </div>
    );
    return slot ? createPortal(pill, slot) : null;
  }

  return (
    <header className="topbar">
      {phase === "installing" ? (
        <div className="status-box">
          <div className="status-row">
            <span>{progress ? progress.stage : t("top.preparing")}</span>
            <span className="muted">
              {progress ? `${progress.done}/${progress.total} · ${pct}%` : ""}
              {progress && progress.speed > 0 ? ` · ${fmtSpeed(progress.speed)}` : ""}
            </span>
          </div>
          <div className="bar">
            <div className={`fill ${progress ? "" : "indeterminate"}`} style={{ width: progress ? `${pct}%` : undefined }} />
          </div>
        </div>
      ) : (
        <div className="status-box compact">
          <span className={`led ${phase === "running" ? "on" : ""}`} />
          {phase === "running" ? t("top.running") : t("top.ready")}
        </div>
      )}
    </header>
  );
}
