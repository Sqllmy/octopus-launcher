import { Bug, FolderOpen, GitBranch } from "lucide-react";
import * as api from "../api";
import type { AppInfo, Settings } from "../api";
import logo from "../assets/Octopus_logo.png";
import { useTranslation } from "../i18n";
import { channelOf, versionLabel } from "../util";
import { CheckButton, UpdateResult, type UpdateState } from "./UpdatesPanel";

/** Panel „About Octopus Launcher”: logo, wersja, kanał, autor, licencja, stack, linki i ścieżki katalogów. */
export default function AboutPanel({ info, settings, u }: { info: AppInfo | null; settings: Settings; u: UpdateState }) {
  const { t } = useTranslation();
  const repo = info?.repository ?? "";
  const open = (url: string) => api.openUrl(url).catch(() => {});
  const dirs: [string, string, string][] = [
    ["instances", "instances/", info?.instancesDir ?? ""],
    ["runtime", "runtime/", info?.runtimeDir ?? ""],
    ["custom", "custom/", info?.customDir ?? ""],
  ];
  return (
    <>
      <section className="panel pad-lg">
        <div className="about-hero">
          <img src={logo} alt="Octopus Launcher" draggable={false} />
          <div>
            <h2>Octopus Launcher</h2>
            <div className="tags">
              <span className="tag mono">{info ? versionLabel(info.version) : "…"}</span>
              {info && channelOf(info.version) && <span className="tag" title={t("about.buildChannel")}>{t(`settings.gen.channel.${channelOf(info.version)}`)}</span>}
              {info && channelOf(info.version) !== settings.updateChannel && <span className="tag muted" title={t("about.updateChannel")}>{t("about.updatesFrom", { c: t(`settings.gen.channel.${settings.updateChannel}`) })}</span>}
            </div>
            <p className="muted small">{t("about.tagline")}</p>
          </div>
        </div>
        <dl className="facts">
          <dt>{t("about.author")}</dt>
          <dd>{info?.authors || "Sqllmy"}</dd>
          <dt>{t("about.license")}</dt>
          <dd>GNU GPL-3.0</dd>
          <dt>{t("about.stack")}</dt>
          <dd>Tauri v{info?.tauriVersion ?? "2"} · Rust · React · TypeScript · Vite</dd>
          <dt>{t("about.platform")}</dt>
          <dd>{info ? `${info.os} / ${info.arch}` : "…"}</dd>
        </dl>
        <div className="about-links">
          <button className="ghost" disabled={!repo} onClick={() => open(repo)}>
            <GitBranch size={15} className="ic" />{t("about.repo")}
          </button>
          <button className="ghost" disabled={!repo} onClick={() => open(`${repo.replace(/\/$/, "")}/issues/new`)}>
            <Bug size={15} className="ic" />{t("about.report")}
          </button>
        </div>
      </section>

      <section className="panel pad-lg">
        <h3>{t("upd.l.title")}</h3>
        <div className="btn-row"><CheckButton u={u} /></div>
        <UpdateResult u={u} settings={settings} />
      </section>

      <section className="panel pad-lg">
        <h3>{t("about.dirs")}</h3>
        {dirs.map(([id, label, path]) => (
          <div key={id} className="path-row">
            <div className="acct-text">
              <b>{label}</b>
              <code title={path}>{path || "…"}</code>
            </div>
            <button className="ghost sm" onClick={() => api.openDataDir(id).catch(() => {})}>
              <FolderOpen size={14} className="ic" />{t("settings.gen.openFolder")}
            </button>
          </div>
        ))}
      </section>
    </>
  );
}
