import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { GitBranch, Newspaper, Settings, X } from "lucide-react";
import * as api from "../api";
import logo from "../assets/Octopus_logo.png";
import { useTranslation } from "../i18n";
import { channelOf, versionLabel } from "../util";

const nav = (target: string) => window.dispatchEvent(new CustomEvent("octopus:nav", { detail: target }));

/**
 * Panel marki (klik w logo): szeroka karta – blok z logo, wersją i kanałem po lewej, licencja i skróty po prawej.
 * Osobny od „O programie”; skróty do Ustawień/Aktualności zmieniają zakładkę tylko na wyraźne życzenie użytkownika.
 */
export default function BrandPanel({ version, onClose }: { version: string; onClose: () => void }) {
  const { t } = useTranslation();
  const [closing, setClosing] = useState(false);
  const [repo, setRepo] = useState("");
  const channel = channelOf(version);
  const close = () => {
    setClosing(true);
    setTimeout(onClose, 180);
  };
  useEffect(() => {
    api.appInfo().then((i) => setRepo(i.repository)).catch(() => {});
    const h = (e: KeyboardEvent) => e.key === "Escape" && close();
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  const go = (target: string) => {
    onClose();
    nav(target);
  };
  return createPortal(
    <div className={`modal-backdrop ${closing ? "closing" : ""}`} onMouseDown={(e) => e.target === e.currentTarget && close()}>
      <div className="brand-panel" role="dialog" aria-label="Octopus Launcher">
        <button className="x brand-x" onClick={close} aria-label={t("common.close")} autoFocus>
          <X size={18} />
        </button>
        <div className="brand-hero">
          <img src={logo} alt="Octopus Launcher" draggable={false} />
          <div className="brand-ver">v{versionLabel(version)}</div>
          {channel && <span className={`brand-chan ${channel}`}>{t(`settings.gen.channel.${channel}`)}</span>}
        </div>
        <div className="brand-body">
          <h2>Octopus Launcher</h2>
          <p className="brand-license">{t("brand.license")}</p>
          <div className="brand-actions">
            <button className="ghost" disabled={!repo} onClick={() => api.openUrl(repo).catch(() => {})}>
              <GitBranch size={15} className="ic" />{t("brand.github")}
            </button>
            <button className="ghost" onClick={() => go("settings:general")}>
              <Settings size={15} className="ic" />{t("brand.settings")}
            </button>
            <button className="ghost" onClick={() => go("news")}>
              <Newspaper size={15} className="ic" />{t("brand.news")}
            </button>
          </div>
          <small className="muted brand-hint">{t("brand.hint")}</small>
        </div>
      </div>
    </div>,
    document.body,
  );
}
