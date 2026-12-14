import { useEffect, useState } from "react";
import { Layers, Pencil, Plus, Trash2 } from "lucide-react";
import * as api from "../api";
import type { ApplyResult, Favorite, FavPack, Instance } from "../api";
import { useTranslation } from "../i18n";
import CustomSelect from "./CustomSelect";
import PackInstanceDialog from "./PackInstanceDialog";

/** Zestawy ulubionych: tworzenie, edycja, dodawanie do instancji i tworzenie instancji z zestawu. */
export default function FavPacksPanel({
  favorites,
  inst,
  instances,
  onApplied,
  onCreatedInstance,
}: {
  favorites: Favorite[];
  inst: Instance | null;
  instances: Instance[];
  onApplied?: () => void;
  onCreatedInstance?: (i: Instance) => void;
}) {
  const { t } = useTranslation();
  const [packs, setPacks] = useState<FavPack[]>([]);
  const [edit, setEdit] = useState<{ id: string | null; name: string; items: string[] } | null>(null);
  const [creating, setCreating] = useState<FavPack | null>(null);
  const [target, setTarget] = useState<Record<string, string>>({});
  const [result, setResult] = useState<ApplyResult | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const reload = () => api.favPacksList().then(setPacks).catch((e) => setError(String(e)));
  useEffect(() => {
    reload();
  }, []);

  const save = async () => {
    if (!edit) return;
    try {
      await api.favPackSave(edit.id, edit.name, edit.items);
      setEdit(null);
      reload();
    } catch (e) {
      setError(String(e));
    }
  };

  const addTo = async (p: FavPack) => {
    const id = inst?.id ?? target[p.id];
    if (!id) return;
    setBusy(p.id);
    setError(null);
    try {
      setResult(await api.favPackApply(p.id, id));
      onApplied?.();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  };

  if (edit) {
    return (
      <div className="form">
        <label className="field">
          <span>{t("pack.name")}</span>
          <input autoFocus maxLength={60} placeholder={t("pack.namePlaceholder")} value={edit.name} onChange={(e) => setEdit({ ...edit, name: e.target.value })} />
        </label>
        <div className="field">
          <span>{t("pack.items", { n: edit.items.length })}</span>
          <div className="missing-list">
            {favorites.length === 0 && <div className="muted pad">{t("fav.empty")}</div>}
            {(["mod", "shader", "resourcepack"] as const).flatMap((k) =>
              favorites
                .filter((f) => f.kind === k)
                .map((f) => (
                  <label key={f.id} className="missing-row check">
                    <input
                      type="checkbox"
                      checked={edit.items.includes(f.id)}
                      onChange={(e) => setEdit({ ...edit, items: e.target.checked ? [...edit.items, f.id] : edit.items.filter((x) => x !== f.id) })}
                    />
                    <div className="acct-text">
                      <b>{f.name}</b>
                      <small className="muted">
                        {t(`fav.kind.${k}`)} · {f.mcVersions.length ? f.mcVersions.join(", ") : t("fav.allVersions")} · {f.loaders.join(", ") || "—"}
                      </small>
                    </div>
                  </label>
                )),
            )}
          </div>
        </div>
        {error && <div className="err">{error}</div>}
        <div className="actions">
          <button className="ghost" onClick={() => setEdit(null)}>{t("common.cancel")}</button>
          <button className="primary" disabled={!edit.name.trim()} onClick={save}>{t("common.save")}</button>
        </div>
      </div>
    );
  }

  return (
    <div className="form">
      <div className="missing-list">
        {packs.length === 0 && <div className="muted pad">{t("pack.none")}</div>}
        {packs.map((p) => (
          <div key={p.id} className="missing-row pack-row">
            <Layers size={16} className="fav-star" />
            <div className="acct-text">
              <b>{p.name}</b>
              <small className="muted">{t("pack.count", { n: p.items.length })}</small>
            </div>
            {!inst && (
              <div className="pack-target">
                <CustomSelect value={target[p.id] ?? ""} onChange={(e) => setTarget({ ...target, [p.id]: e.target.value })}>
                  <option value="">{t("pack.pickInstance")}</option>
                  {instances.map((i) => (
                    <option key={i.id} value={i.id}>{i.name} · {i.mcVersion}</option>
                  ))}
                </CustomSelect>
              </div>
            )}
            <button className="ghost sm" disabled={busy === p.id || (!inst && !target[p.id]) || p.items.length === 0} onClick={() => addTo(p)}>
              {busy === p.id ? <span className="spinner sm" /> : t("pack.addToInstance")}
            </button>
            <button className="primary sm" disabled={p.items.length === 0} onClick={() => setCreating(p)}>{t("pack.createInstance")}</button>
            <button className="ghost sm" title={t("fav.edit")} onClick={() => setEdit({ id: p.id, name: p.name, items: p.items })}><Pencil size={14} /></button>
            <button className="ghost sm danger" title={t("fav.remove")} onClick={() => api.favPackRemove(p.id).then(reload)}><Trash2 size={14} /></button>
          </div>
        ))}
      </div>
      <button className="ghost" onClick={() => setEdit({ id: null, name: "", items: [] })}>
        <Plus size={15} className="ic" />{t("pack.new")}
      </button>
      {result && (
        <div className="notice">{t("fav.result", { copied: result.copied.length + result.installed.length, skipped: result.skipped.length, failed: result.failed.length })}</div>
      )}
      {error && <div className="err">{error}</div>}
      {creating && (
        <PackInstanceDialog
          pack={creating}
          onCreated={(i) => {
            onCreatedInstance?.(i);
          }}
          onClose={() => setCreating(null)}
        />
      )}
    </div>
  );
}
