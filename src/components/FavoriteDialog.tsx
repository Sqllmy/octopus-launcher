import { useState } from "react";
import { Plus, Star, X } from "lucide-react";
import { useTranslation } from "../i18n";
import { FAV_LOADERS } from "../favorites";
import Modal from "./Modal";

/** Wybór obsługiwanych wersji Minecrafta i loaderów dla ulubionej pozycji. */
export default function FavoriteDialog({
  title,
  kind,
  initialMc,
  initialLoaders,
  confirmLabel,
  onSave,
  onClose,
}: {
  title: string;
  kind: "mod" | "shader" | "resourcepack";
  initialMc: string[];
  initialLoaders: string[];
  confirmLabel?: string;
  onSave: (mc: string[], loaders: string[]) => Promise<void> | void;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const [mc, setMc] = useState(initialMc);
  const [draft, setDraft] = useState("");
  const [loaders, setLoaders] = useState(initialLoaders.length ? initialLoaders : kind === "mod" ? [] : ["any"]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const addMc = () => {
    const v = draft
      .split(/[\s,;]+/)
      .map((x) => x.trim())
      .filter((x) => /^\d+\.\d+(\.\d+)?([-\w.]*)?$/.test(x));
    if (v.length) setMc((l) => [...new Set([...l, ...v])]);
    setDraft("");
  };
  const toggle = (l: string) => setLoaders((cur) => (cur.includes(l) ? cur.filter((x) => x !== l) : [...cur, l]));

  const save = async () => {
    setBusy(true);
    setError(null);
    try {
      await onSave(mc, loaders);
      onClose();
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  };

  return (
    <Modal title={title} onClose={onClose}>
      <div className="form">
        <div className="field">
          <span>{t("fav.mcVersions")}</span>
          <div className="chips">
            {mc.map((v) => (
              <button key={v} className="chip on" onClick={() => setMc((l) => l.filter((x) => x !== v))} title={t("common.remove")}>
                {v} <X size={12} className="ic r" />
              </button>
            ))}
            {mc.length === 0 && <small className="muted">{t("fav.allVersions")}</small>}
          </div>
          <div className="btn-row">
            <input placeholder="1.20.1" value={draft} onChange={(e) => setDraft(e.target.value)} onKeyDown={(e) => e.key === "Enter" && addMc()} />
            <button className="ghost sm" onClick={addMc} disabled={!draft.trim()}>
              <Plus size={14} className="ic" />{t("common.add")}
            </button>
          </div>
        </div>
        <div className="field">
          <span>{t("fav.loaders")}</span>
          <div className="chips">
            {FAV_LOADERS.map((l) => (
              <button key={l} className={`chip ${loaders.includes(l) ? "on" : ""}`} onClick={() => toggle(l)}>
                {l === "any" ? t("fav.anyLoader") : l}
              </button>
            ))}
          </div>
          <small className="muted">{kind === "mod" ? t("fav.loadersHintMod") : t("fav.loadersHintPack")}</small>
        </div>
        {error && <div className="err">{error}</div>}
        <div className="actions">
          <button className="ghost" onClick={onClose}>{t("common.cancel")}</button>
          <button className="primary" disabled={busy || (kind === "mod" && loaders.length === 0)} onClick={save}>
            <Star size={14} className="ic" />{confirmLabel ?? t("fav.add")}
          </button>
        </div>
      </div>
    </Modal>
  );
}
