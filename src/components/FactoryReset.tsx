import { useState } from "react";
import { AlertTriangle, RotateCcw } from "lucide-react";
import * as api from "../api";
import { useTranslation } from "../i18n";
import Modal from "./Modal";

/** Przywracanie ustawień fabrycznych z potwierdzeniem; usuwanie instancji jest osobną, domyślnie wyłączoną opcją. */
export default function FactoryReset() {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const [del, setDel] = useState(false);
  const [typed, setTyped] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const word = t("reset.word");
  const ok = typed.trim().toLowerCase() === word.toLowerCase();

  const close = () => {
    setOpen(false);
    setDel(false);
    setTyped("");
    setError(null);
  };
  const run = async () => {
    setBusy(true);
    setError(null);
    try {
      await api.factoryReset(del);
      try {
        localStorage.clear();
      } catch {
        /* brak localStorage */
      }
      window.location.reload();
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  };

  return (
    <section className="panel pad-lg danger-zone">
      <h3>{t("reset.title")}</h3>
      <small className="muted">{t("reset.hint")}</small>
      <div className="btn-row">
        <button className="ghost danger" onClick={() => setOpen(true)}>
          <RotateCcw size={15} className="ic" />{t("reset.button")}
        </button>
      </div>
      {open && (
        <Modal title={t("reset.title")} onClose={() => !busy && close()}>
          <div className="reset-body">
            <div className="notice warn-box">
              <AlertTriangle size={18} className="ic" />
              <div>
                <b>{t("reset.warning")}</b>
                <ul>
                  <li>{t("reset.item.settings")}</li>
                  <li>{t("reset.item.accounts")}</li>
                  <li>{t("reset.item.groups")}</li>
                  <li>{t("reset.item.cache")}</li>
                </ul>
                <small className="muted">{t("reset.kept")}</small>
              </div>
            </div>
            <label className={`check reset-del ${del ? "on" : ""}`}>
              <input type="checkbox" checked={del} disabled={busy} onChange={(e) => setDel(e.target.checked)} />
              <span>
                <b>{t("reset.deleteInstances")}</b>
                <small className="muted">{del ? t("reset.deleteOn") : t("reset.deleteOff")}</small>
              </span>
            </label>
            <label className="field">
              <span>{t("reset.typeToConfirm", { word })}</span>
              <input value={typed} disabled={busy} spellCheck={false} onChange={(e) => setTyped(e.target.value)} />
            </label>
            {error && <div className="err">{error}</div>}
            <div className="btn-row reset-actions">
              <button className="ghost" disabled={busy} onClick={close}>{t("common.cancel")}</button>
              <button className="primary danger-btn" disabled={!ok || busy} onClick={run}>
                {busy ? <span className="spinner sm" /> : t("reset.confirm")}
              </button>
            </div>
          </div>
        </Modal>
      )}
    </section>
  );
}
