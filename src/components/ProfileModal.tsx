import { useEffect, useState } from "react";
import { ExternalLink } from "lucide-react";
import * as api from "../api";
import type { AccountView, ProfileHistory } from "../api";
import { useTranslation } from "../i18n";
import Modal from "./Modal";
import SkinHead from "./SkinHead";

/** Profil konta: lokalnie zapisana historia nicków i skinów + odnośnik do NameMC. */
export default function ProfileModal({ account, onClose }: { account: AccountView; onClose: () => void }) {
  const { t, lang } = useTranslation();
  const [h, setH] = useState<ProfileHistory | null>(null);
  const [error, setError] = useState<string | null>(null);
  const isMs = account.kind === "microsoft";

  useEffect(() => {
    if (!isMs) return;
    api.profileHistory(account.uuid).then(setH).catch((e) => setError(String(e)));
  }, [account.uuid, isMs]);

  const when = (u: number) => new Date(u * 1000).toLocaleString(lang, { dateStyle: "medium", timeStyle: "short" });

  return (
    <Modal title={t("profile.title")} onClose={onClose} wide>
      <div className="pf-head">
        <SkinHead account={account} name={account.username} size={64} />
        <div className="pf-id">
          <b>{account.username}</b>
          <small className="muted">{account.uuid}</small>
        </div>
        {isMs && (
          <button className="ghost" onClick={() => api.openUrl(`https://namemc.com/profile/${encodeURIComponent(account.username)}`).catch(() => {})} title={t("profile.namemc")}>
            <ExternalLink size={15} className="ic" />{t("profile.namemc")}
          </button>
        )}
      </div>
      {!isMs && <div className="notice">{t("profile.offline")}</div>}
      {error && <div className="err">{error}</div>}
      {isMs && h && (
        <div className="pf-cols">
          <section>
            <h4>{t("profile.names")}</h4>
            {h.names.length === 0 ? <p className="muted small">{t("profile.empty")}</p> : (
              <ul className="pf-list">
                {h.names.map((n, i) => (
                  <li key={i}>
                    <b>{n.name}</b>
                    {i === 0 && <span className="tag sm">{t("profile.current")}</span>}
                    <small className="muted">{when(n.seen)}</small>
                  </li>
                ))}
              </ul>
            )}
          </section>
          <section>
            <h4>{t("profile.skins")}</h4>
            {h.skins.length === 0 ? <p className="muted small">{t("profile.empty")}</p> : (
              <ul className="pf-skins">
                {h.skins.map((s, i) => (
                  <li key={s.hash}>
                    {s.dataUrl ? <img src={s.dataUrl} alt="" className="pf-skin-img" draggable={false} /> : <span className="pf-skin-img" />}
                    <small>{s.variant === "slim" ? t("profile.slim") : t("profile.classic")}</small>
                    {i === 0 && <span className="tag sm">{t("profile.current")}</span>}
                    <small className="muted">{when(s.seen)}</small>
                  </li>
                ))}
              </ul>
            )}
          </section>
        </div>
      )}
      {isMs && <small className="muted">{t("profile.note")}</small>}
    </Modal>
  );
}
