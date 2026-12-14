import { useState } from "react";
import * as api from "../api";
import type { Instance, Loader, VersionEntry } from "../api";
import { useTranslation } from "../i18n";
import { LOADER_LABEL } from "../util";
import IconPicker from "./IconPicker";
import Modal from "./Modal";
import VersionPicker from "./VersionPicker";

export const COLORS = ["#e12525", "#f97316", "#eab308", "#22c55e", "#06b6d4", "#3b82f6", "#a855f7", "#ec4899"];

export default function NewInstanceModal({
  versions,
  versionsError,
  onCreated,
  onClose,
}: {
  versions: VersionEntry[];
  versionsError: string | null;
  onCreated: (i: Instance) => void;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const [name, setName] = useState("");
  const [version, setVersion] = useState(versions.find((v) => v.type === "release")?.id ?? "");
  const [loader, setLoader] = useState<Loader>("vanilla");
  const [color, setColor] = useState(COLORS[0]);
  const [icon, setIcon] = useState("pickaxe");
  const [image, setImage] = useState<string | null>(null);
  const [withFavs, setWithFavs] = useState(false);
  const [picking, setPicking] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const create = async () => {
    setBusy(true);
    setError(null);
    try {
      const inst = await api.createInstance({ name, mcVersion: version, loader, color, icon });
      if (image) {
        await api.setInstanceIcon(inst.id, image).catch(() => {});
        inst.iconData = image;
      }
      if (withFavs) await api.favoritesApply(inst.id).catch(() => {});
      onCreated(inst);
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  };

  return (
    <>
      <Modal title={t("new.title")} onClose={onClose}>
        <div className="form">
          <label className="field">
            <span>{t("new.name")}</span>
            <input autoFocus maxLength={40} placeholder={t("new.namePlaceholder")} value={name} onChange={(e) => setName(e.target.value)} />
          </label>

          <div className="field">
            <span>{t("new.mcVersion")}</span>
            <button className="select-btn" onClick={() => setPicking(true)}>
              <b>{version || t("new.choose")}</b>
              <span className="muted">{t("new.change")} ›</span>
            </button>
          </div>

          <div className="field">
            <span>{t("new.loader")}</span>
            <div className="seg">
              {(["vanilla", "fabric", "forge", "neoforge"] as Loader[]).map((l) => (
                <button key={l} className={loader === l ? "on" : ""} onClick={() => setLoader(l)}>
                  {LOADER_LABEL[l]}
                </button>
              ))}
            </div>
          </div>

          <div className="field">
            <span>{t("new.colorIcon")}</span>
            <div className="swatches">
              {COLORS.map((c) => (
                <button key={c} className={`swatch ${color === c ? "on" : ""}`} style={{ background: c }} onClick={() => setColor(c)} aria-label={c} />
              ))}
            </div>
            <IconPicker icon={icon} hasImage={!!image} onEmoji={setIcon} onFile={setImage} onClearImage={() => setImage(null)} />
          </div>

          <label className="check">
            <input type="checkbox" checked={withFavs} onChange={(e) => setWithFavs(e.target.checked)} />
            {t("fav.withNew")}
          </label>

          {error && <div className="err">{error}</div>}
          <div className="actions">
            <button className="ghost" onClick={onClose}>
              {t("common.cancel")}
            </button>
            <button className="primary" disabled={busy || !name.trim() || !version} onClick={create}>
              {t("new.create")}
            </button>
          </div>
        </div>
      </Modal>
      {picking && (
        <VersionPicker
          versions={versions}
          error={versionsError}
          current={version}
          onPick={(id) => {
            setVersion(id);
            setPicking(false);
          }}
          onClose={() => setPicking(false)}
        />
      )}
    </>
  );
}
