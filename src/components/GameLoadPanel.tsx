import { Gauge } from "lucide-react";
import { useTranslation } from "../i18n";
import { fmtPlaytime } from "../util";
import { useGameMetrics } from "../useGameMetrics";

function Bar({ label, value, text, na }: { label: string; value: number | null; text: string; na?: boolean }) {
  const pct = value == null ? 0 : Math.max(0, Math.min(100, value));
  return (
    <div className="gl-row">
      <span className="gl-label">{label}</span>
      <span className="gl-bar" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(pct)}>
        <i style={{ width: `${pct}%` }} />
      </span>
      <b className={`gl-val ${na ? "na" : ""}`}>{text}</b>
    </div>
  );
}

/** Panel obciążenia podczas gry: CPU, RAM, GPU (jeśli dostępne) i czas sesji. */
export default function GameLoadPanel({ running }: { running: boolean }) {
  const { t } = useTranslation();
  const m = useGameMetrics(running);
  return (
    <div className="gl-panel panel">
      <div className="gl-head">
        <h3><Gauge size={15} className="ic" />{t("load.title")}</h3>
      </div>
      {!running || !m || !m.running ? (
        <p className="muted small">{t("load.idle")}</p>
      ) : (
        <div className="gl-grid">
          <Bar label="CPU" value={m.cpuPercent} text={`${m.cpuPercent.toFixed(0)}%`} />
          <Bar label="RAM" value={m.sysMemTotalMb ? (m.memMb / m.sysMemTotalMb) * 100 : 0} text={`${(m.memMb / 1024).toFixed(2)} GB`} />
          <Bar label="GPU" value={m.gpuPercent} text={m.gpuPercent == null ? t("load.gpuNA") : `${m.gpuPercent.toFixed(0)}%`} na={m.gpuPercent == null} />
          <div className="gl-row">
            <span className="gl-label">{t("load.session")}</span>
            <b className="gl-val gl-time">{fmtPlaytime(m.sessionSecs)}</b>
            <span className="muted small gl-sys">{t("load.system", { cpu: m.sysCpuPercent.toFixed(0), used: (m.sysMemUsedMb / 1024).toFixed(1), total: (m.sysMemTotalMb / 1024).toFixed(1) })}</span>
          </div>
        </div>
      )}
    </div>
  );
}
