import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import RichText from "./RichText";
import { Download, RefreshCw, RotateCw } from "lucide-react";
import * as api from "../api";
import type { AppInfo, ReleaseEntry, Settings, UpdateCheck, UpdaterProgress } from "../api";
import { useTranslation } from "../i18n";
import { cmpSemver, fmtDate, fmtSize, versionLabel } from "../util";
import CustomSelect from "./CustomSelect";

type Phase = "idle" | "downloading" | "installing" | "ready" | "error";

/** Przycisk „Zaktualizuj i uruchom ponownie” z postępem pobierania (downloaded / total). */
export function InstallUpdate({ channel, url, compact, tag, warn }: { channel: string; url: string; compact?: boolean; tag?: string; warn?: string }) {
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
    if (warn && !confirm(warn)) return;
    setErr(null);
    setProg(null);
    setPhase("downloading");
    try {
      await api.installLauncherUpdate(channel, tag);
      setPhase("ready");
      await api.appRestart();
    } catch (e) {
      setErr(String(e));
      setPhase("error");
    }
  }, [channel, tag, warn]);

  const pct = prog?.total ? Math.min(100, Math.round((prog.downloaded / prog.total) * 100)) : null;
  const busy = phase === "downloading" || phase === "installing";
  return (
    <div className={`self-update ${compact ? "compact" : ""}`}>
      <div className="btn-row">
        <button className="primary sm" disabled={busy || phase === "ready"} onClick={start}>
          {busy ? <span className="spinner sm" /> : <RotateCw size={14} className="ic" />}
          {phase === "ready" ? t("upd.l.restarting") : phase === "installing" ? t("upd.l.installing") : busy ? t("upd.l.downloading") : tag ? t("upd.l.installVersion", { v: tag }) : t("upd.l.installRestart")}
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

/** Baner na górze widoku Start: nowe wydanie Stable lub RC w kanale wybranym przez użytkownika (nightly ma własne powiadomienia). */
export function UpdateBanner({ u, settings }: { u: UpdateState; settings: Settings }) {
  const { t } = useTranslation();
  const [hidden, setHidden] = useState<string | null>(null);
  const r = u.check;
  if (!r || !r.updateAvailable || !r.latest || r.channel !== settings.updateChannel || hidden === r.latest.tag) return null;
  if (r.channel !== "stable" && r.channel !== "rc") return null;
  const tag = r.latest.tag;
  return (
    <div className={`update-banner ${r.channel}`} role="status">
      <span className="update-banner-text">
        <b>{t("upd.l.available", { v: tag })}</b>
        <span className="tag sm">{t(`settings.gen.channel.${r.channel}`)}</span>
      </span>
      <InstallUpdate channel={r.channel} url={r.latest.url} compact />
      <button className="ghost sm" onClick={() => window.dispatchEvent(new CustomEvent("octopus:nav", { detail: "settings:updates" }))}>{t("upd.l.details")}</button>
      <button className="ghost sm" onClick={() => setHidden(tag)}>{t("upd.l.later")}</button>
    </div>
  );
}

export const CHANNELS = ["stable", "rc", "nightly"] as const;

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

/** Lista wydań wybranego kanału z możliwością instalacji konkretnej wersji (także starszej – z ostrzeżeniem). */
function VersionPicker({ channel, current }: { channel: string; current: string }) {
  const { t } = useTranslation();
  const [list, setList] = useState<ReleaseEntry[] | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [tag, setTag] = useState("");

  const load = useCallback(
    (force: boolean) => {
      let cancelled = false;
      setLoading(true);
      setErr(null);
      api
        .listLauncherReleases(channel, force)
        .then((l) => !cancelled && setList(l))
        .catch((e) => !cancelled && (setList(null), setErr(String(e))))
        .finally(() => !cancelled && setLoading(false));
      return () => {
        cancelled = true;
      };
    },
    [channel],
  );
  useEffect(() => {
    setTag("");
    setList(null);
    return load(false);
  }, [load]);

  const sel = list?.find((r) => r.tag === tag) ?? null;
  const down = !!sel && cmpSemver(sel.tag, current) < 0;
  const warn = sel ? (down ? t("upd.l.downgradeWarn", { v: sel.tag, cur: current }) : sel.prerelease ? t("upd.l.testWarn", { v: sel.tag }) : undefined) : undefined;
  const label = (r: ReleaseEntry) => [r.tag, r.latest && t("upd.l.tagLatest"), r.prerelease && t("upd.l.tagPre"), r.installed && t("upd.l.tagInstalled")].filter(Boolean).join(" · ");

  return (
    <div className="field ver-picker">
      <span>{t("upd.l.versions")}</span>
      <div className="btn-row">
        <CustomSelect value={tag} onChange={(e) => setTag(e.target.value)} disabled={loading || !list?.length}>
          <option value="">{loading ? t("common.loading") : list?.length ? t("upd.l.pickVersion") : t("upd.l.noVersions")}</option>
          {list?.map((r) => (
            <option key={r.tag} value={r.tag} disabled={r.installed}>{label(r)}</option>
          ))}
        </CustomSelect>
        <button className="ghost sm" disabled={loading} onClick={() => load(true)} title={t("upd.l.refreshList")}>
          {loading ? <span className="spinner sm" /> : <RefreshCw size={14} className="ic" />}
        </button>
      </div>
      {err && <div className="err small">{err}</div>}
      {sel && !sel.installed && (
        <>
          {down && <div className="notice warn small">{t("upd.l.downgradeNote")}</div>}
          <InstallUpdate key={sel.tag} channel={channel} url={sel.url} tag={sel.tag} warn={warn} />
        </>
      )}
    </div>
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
      <label className="field">
        <span>{t("settings.gen.channel")}</span>
        <CustomSelect value={settings.updateChannel} onChange={(e) => onChange({ updateChannel: e.target.value as Settings["updateChannel"] })}>
          {CHANNELS.map((c) => (
            <option key={c} value={c}>{t(`settings.gen.channel.${c}`)}</option>
          ))}
        </CustomSelect>
        <small className="muted">{t(`settings.gen.channelDesc.${settings.updateChannel}`)}</small>
      </label>
      <VersionPicker channel={settings.updateChannel} current={info?.version ?? ""} />
      <label className="check">
        <input type="checkbox" checked={settings.autoCheckUpdates} onChange={(e) => onChange({ autoCheckUpdates: e.target.checked })} />
        {t("upd.l.auto")}
      </label>
      <div className="btn-row"><CheckButton u={u} /></div>
      <UpdateResult u={u} settings={settings} />
    </section>
  );
}
