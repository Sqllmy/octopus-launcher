import RichText from "./RichText";
import { Download, RefreshCw } from "lucide-react";
import * as api from "../api";
import type { AppInfo, Settings, UpdateCheck } from "../api";
import { useTranslation } from "../i18n";
import { fmtDate } from "../util";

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
      <button className="primary sm" onClick={() => api.openUrl(r.latest!.url).catch(() => {})}>
        <Download size={14} className="ic" />{t("upd.l.download")}
      </button>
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
        <dd className="mono">{info?.version ?? "…"}</dd>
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
