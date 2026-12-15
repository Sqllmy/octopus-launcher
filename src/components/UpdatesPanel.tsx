import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import RichText from "./RichText";
import { Download, RefreshCw, RotateCw } from "lucide-react";
import * as api from "../api";
import type { AppInfo, Settings, UpdateCheck, UpdaterProgress } from "../api";
import { useTranslation } from "../i18n";
import { fmtDate, fmtSize, versionLabel } from "../util";

type Phase = "idle" | "downloading" | "installing" | "ready" | "error";

/** Przycisk „Zaktualizuj i uruchom ponownie” z postępem pobierania (downloaded / total). */
export function InstallUpdate({ channel, url, compact }: { channel: string; url: string; compact?: boolean }) {
  const { t } = useTranslation();
  const [phase, setPhase] = useState<Phase>("idle");
  const [prog, setProg] = useState<UpdaterProgress | null>(null);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    const un = listen<UpdaterProgress>("updater-progress", (e) => {
      setProg(e.payload);
      setPhase(e.payload.stage === "installing" ? "installing" : "downloading");
    });
    return () => {
      un.then((f) => f());
    };
  }, []);

  const start = useCallback(async () => {
    setErr(null);
    setProg(null);
    setPhase("downloading");
    try {
      await api.installLauncherUpdate(channel);
      setPhase("ready");
      await api.appRestart();
    } catch (e) {
      setErr(String(e));
      setPhase("error");
    }
  }, [channel]);

  const pct = prog?.total ? Math.min(100, Math.round((prog.downloaded / prog.total) * 100)) : null;
  const busy = phase === "downloading" || phase === "installing";
  return (
    <div className={`self-update ${compact ? "compact" : ""}`}>
      <div className="btn-row">
        <button className="primary sm" disabled={busy || phase === "ready"} onClick={start}>
          {busy ? <span className="spinner sm" /> : <RotateCw size={14} className="ic" />}
          {phase === "ready" ? t("upd.l.restarting") : phase === "installing" ? t("upd.l.installing") : busy ? t("upd.l.downloading") : t("upd.l.installRestart")}
        </button>
        {!busy && phase !== "ready" && (
          <button className="ghost sm" onClick={() => api.openUrl(url).catch(() => {})}>
            <Download size={14} className="ic" />{t("upd.l.download")}
          </button>
        )}
      </div>
      {phase === "downloading" && (
        <div className="upd-progress" role="progressbar" aria-valuenow={pct ?? undefined}>
          <i style={{ width: `${pct ?? 100}%` }} className={pct == null ? "indeterminate" : ""} />
          <small className="muted">{prog ? `${fmtSize(prog.downloaded)}${prog.total ? ` / ${fmtSize(prog.total)}` : ""}${pct != null ? ` · ${pct}%` : ""}` : "…"}</small>
        </div>
      )}
      {err && <div className="err small">{err}</div>}
    </div>
  );
}

/** Pasek nad treścią, gdy dostępna jest nowa wersja launchera. */
export function UpdateBanner({ u, settings }: { u: UpdateState; settings: Settings }) {
  const { t } = useTranslation();
  const [hidden, setHidden] = useState<string | null>(null);
  const r = u.check;
  if (!r || !r.updateAvailable || !r.latest || r.channel !== settings.updateChannel || hidden === r.latest.tag) return null;
  return (
    <div className="update-banner" role="status">
      <b>{t("upd.l.available", { v: r.latest.tag })}</b>
      <InstallUpdate channel={r.channel} url={r.latest.url} compact />
      <button className="ghost sm" onClick={() => setHidden(r.latest!.tag)}>{t("upd.l.later")}</button>
    </div>
  );
}

export const CHANNELS = ["release", "notr"] as const;

export interface UpdateState {
  check: UpdateCheck | null;
  busy: boolean;
  error: string | null;
  onCheck: () => void;
}

/** Wynik sprawdzania aktualizacji launchera (wspólny dla Ustawień i panelu About). */
export function UpdateResult({ u, settings }: { u: UpdateState; settings: Settings }) {
  const { t } = useTranslation();
  const r = u.check;
  if (u.error) return <div className="err">{u.error}</div>;
  if (!r || r.channel !== settings.updateChannel) return null;
  if (!r.latest) return <div className="notice">{t("upd.l.noReleases", { channel: t(`settings.gen.channel.${r.channel}`) })}</div>;
  return r.updateAvailable ? (
    <div className="notice">
      <b>{t("upd.l.available", { v: r.latest.tag })}</b>
      {r.latest.notes && (
        <div className="release-notes">
          <RichText text={r.latest.notes.replace(/^\s*#{1,3}\s*\[?v?\d[^\n]*\n/, "").trim()} format="markdown" />
        </div>
      )}
      <InstallUpdate channel={r.channel} url={r.latest.url} />
    </div>
  ) : (
    <div className="notice">{t("upd.l.upToDate", { v: r.current })}</div>
  );
}

export function CheckButton({ u }: { u: UpdateState }) {
  const { t } = useTranslation();
  return (
    <button className="ghost" disabled={u.busy} onClick={u.onCheck}>
      {u.busy ? <span className="spinner sm" /> : <RefreshCw size={15} className="ic" />}
      {t("upd.l.checkNow")}
    </button>
  );
}

export default function UpdatesPanel({ settings, info, u, onChange }: { settings: Settings; info: AppInfo | null; u: UpdateState; onChange: (p: Partial<Settings>) => void }) {
  const { t, lang } = useTranslation();
  return (
    <section className="panel pad-lg">
      <h3>{t("upd.l.title")}</h3>
      <dl className="facts">
        <dt>{t("upd.l.installed")}</dt>
        <dd className="mono">{info ? versionLabel(info.version) : "…"}</dd>
        <dt>{t("upd.l.lastCheck")}</dt>
        <dd>{settings.lastUpdateCheck ? fmtDate(settings.lastUpdateCheck, lang) + " " + new Date(settings.lastUpdateCheck * 1000).toLocaleTimeString(lang) : t("upd.l.never")}</dd>
      </dl>
      <div className="field">
        <span>{t("settings.gen.channel")}</span>
        <div className="seg">
          {CHANNELS.map((c) => (
            <button key={c} className={settings.updateChannel === c ? "on" : ""} onClick={() => onChange({ updateChannel: c })}>
              {t(`settings.gen.channel.${c}`)}
            </button>
          ))}
        </div>
        <small className="muted">{t(`settings.gen.channelDesc.${settings.updateChannel}`)}</small>
      </div>
      <label className="check">
        <input type="checkbox" checked={settings.autoCheckUpdates} onChange={(e) => onChange({ autoCheckUpdates: e.target.checked })} />
        {t("upd.l.auto")}
      </label>
      <div className="btn-row"><CheckButton u={u} /></div>
      <UpdateResult u={u} settings={settings} />
    </section>
  );
}
