import { useEffect, useMemo, useState } from "react";
import { CheckCircle2, Layers, MinusCircle, Sparkles } from "lucide-react";
import * as api from "../api";
import type { FavPack, Instance, Loader, PackItem, VersionEntry } from "../api";
import { useTranslation } from "../i18n";
import { LOADER_LABEL } from "../util";
import CustomSelect from "./CustomSelect";
import Modal from "./Modal";
import { COLORS } from "./NewInstanceModal";

/** Tworzy nową instancję z zestawu ulubionych: wybór wersji i loadera, podgląd zgodności składników. */
export default function PackInstanceDialog({ pack, onCreated, onClose }: { pack: FavPack; onCreated: (i: Instance) => void; onClose: () => void }) {
  const { t } = useTranslation();
  const [versions, setVersions] = useState<VersionEntry[]>([]);
  const [mc, setMc] = useState("");
  const [loader, setLoader] = useState<Loader>("fabric");
  const [name, setName] = useState(pack.name);
  const [items, setItems] = useState<PackItem[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .getVersions()
      .then((v) => {
        const rel = v.filter((x) => x.type === "release");
        setVersions(rel);
        setMc((cur) => cur || rel[0]?.id || "");
      })
      .catch((e) => setError(String(e)));
  }, []);

  useEffect(() => {
    if (!mc) return;
    api.favPackPreview(pack.id, mc, loader).then(setItems).catch((e) => setError(String(e)));
  }, [pack.id, mc, loader]);

  const usable = useMemo(() => items.filter((i) => i.status !== "unsupported").length, [items]);

  const create = async () => {
    setBusy(true);
    setError(null);
    try {
      const r = await api.favPackCreateInstance(pack.id, {
        name,
        mcVersion: mc,
        loader,
        color: COLORS[Math.floor(Math.random() * COLORS.length)],
        icon: "package",
      });
      onCreated(r.instance);
      onClose();
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  };

  const badge = (s: PackItem["status"]) =>
    s === "compatible" ? (
      <span className="badge ok"><CheckCircle2 size={13} className="ic" />{t("pack.compatible")}</span>
    ) : s === "universal" ? (
      <span className="badge"><Sparkles size={13} className="ic" />{t("pack.universal")}</span>
    ) : (
      <span className="badge bad"><MinusCircle size={13} className="ic" />{t("pack.unsupported")}</span>
    );

  return (
    <Modal title={t("pack.createTitle", { name: pack.name })} onClose={onClose} wide split>
      <div className="form split">
        <label className="field">
          <span>{t("new.name")}</span>
          <input maxLength={40} value={name} onChange={(e) => setName(e.target.value)} />
        </label>
        <div className="row-2">
          <label className="field">
            <span>{t("new.mcVersion")}</span>
            <CustomSelect value={mc} onChange={(e) => setMc(e.target.value)}>
              {versions.map((v) => (
                <option key={v.id} value={v.id}>{v.id}</option>
              ))}
            </CustomSelect>
          </label>
          <div className="field">
            <span>{t("new.loader")}</span>
            <div className="seg">
              {(["vanilla", "fabric", "forge", "neoforge"] as Loader[]).map((l) => (
                <button key={l} className={loader === l ? "on" : ""} onClick={() => setLoader(l)}>{LOADER_LABEL[l]}</button>
              ))}
            </div>
          </div>
        </div>
        <div className="missing-list">
          {items.length === 0 && <div className="muted pad">{t("pack.empty")}</div>}
          {items.map((i) => (
            <div key={i.favId} className={`missing-row ${i.status === "unsupported" ? "dim" : ""}`}>
              <div className="acct-text">
                <b>{i.name}</b>
                <small className="muted">{t(`fav.kind.${i.kind}`)}{i.status === "unsupported" ? ` · ${t("pack.skipped")}` : ""}</small>
              </div>
              {badge(i.status)}
            </div>
          ))}
        </div>
        {error && <div className="err">{error}</div>}
        <div className="actions">
          <button className="ghost" onClick={onClose}>{t("common.cancel")}</button>
          <button className="primary" disabled={busy || !name.trim() || !mc} onClick={create}>
            {busy ? <span className="spinner sm" /> : <><Layers size={14} className="ic" />{t("pack.create", { n: usable })}</>}
          </button>
        </div>
      </div>
    </Modal>
  );
}
