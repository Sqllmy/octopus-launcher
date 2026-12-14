import { useEffect, useState } from "react";
import { Pencil, Star, Trash2 } from "lucide-react";
import * as api from "../api";
import type { ApplyResult, Favorite, Instance } from "../api";
import { useTranslation } from "../i18n";
import { favMatches } from "../favorites";
import FavoriteDialog from "./FavoriteDialog";
import FavPacksPanel from "./FavPacksPanel";
import Modal from "./Modal";

const KINDS = ["mod", "shader", "resourcepack"] as const;

/** Biblioteka ulubionych; z instancją pokazuje dopasowanie i pozwala zastosować pasujące pozycje. */
export default function FavoritesModal({
  inst,
  instances = [],
  initialKind,
  onApplied,
  onCreatedInstance,
  onClose,
}: {
  inst: Instance | null;
  instances?: Instance[];
  onCreatedInstance?: (i: Instance) => void;
  initialKind?: (typeof KINDS)[number];
  onApplied?: () => void;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const [list, setList] = useState<Favorite[]>([]);
  const [view, setView] = useState<"items" | "packs">("items");
  const [kind, setKind] = useState<(typeof KINDS)[number]>(initialKind ?? "mod");
  const [onlyMatching, setOnlyMatching] = useState(!!inst);
  const [editing, setEditing] = useState<Favorite | null>(null);
  const [result, setResult] = useState<ApplyResult | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const reload = () => api.favoritesList().then(setList).catch((e) => setError(String(e)));
  useEffect(() => {
    reload();
  }, []);

  const shown = list.filter((f) => f.kind === kind && (!inst || !onlyMatching || favMatches(f, inst)));
  const matchingAll = inst ? list.filter((f) => favMatches(f, inst)).length : 0;

  const apply = async () => {
    if (!inst) return;
    setBusy(true);
    setError(null);
    try {
      setResult(await api.favoritesApply(inst.id));
      onApplied?.();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Modal title={t("fav.title")} onClose={onClose} wide split>
      <div className="form split">
        {inst && (
          <p className="muted">{t("fav.forInstance", { name: inst.name, mc: inst.mcVersion, loader: inst.loader })}</p>
        )}
        <div className="seg">
          <button className={view === "items" ? "on" : ""} onClick={() => setView("items")}>{t("pack.tabItems")}</button>
          <button className={view === "packs" ? "on" : ""} onClick={() => setView("packs")}>{t("pack.tabPacks")}</button>
        </div>
        {view === "packs" ? (
          <FavPacksPanel favorites={list} inst={inst} instances={instances} onApplied={onApplied} onCreatedInstance={(i) => { onCreatedInstance?.(i); onClose(); }} />
        ) : (
        <>
        <div className="seg">
          {KINDS.map((k) => (
            <button key={k} className={kind === k ? "on" : ""} onClick={() => setKind(k)}>
              {t(`fav.kind.${k}`)} ({list.filter((f) => f.kind === k).length})
            </button>
          ))}
        </div>
        {inst && (
          <label className="check">
            <input type="checkbox" checked={onlyMatching} onChange={(e) => setOnlyMatching(e.target.checked)} />
            {t("fav.onlyMatching")}
          </label>
        )}
        <div className="missing-list">
          {shown.length === 0 && <div className="muted pad">{t("fav.empty")}</div>}
          {shown.map((f) => (
            <div key={f.id} className="missing-row">
              <Star size={16} className="fav-star" fill={inst && favMatches(f, inst) ? "currentColor" : "none"} />
              <div className="acct-text">
                <b>{f.name}</b>
                <small className="muted">
                  {f.mcVersions.length ? f.mcVersions.join(", ") : t("fav.allVersions")} · {f.loaders.length ? f.loaders.join(", ") : "—"} · {f.source}
                </small>
              </div>
              <button className="ghost sm" title={t("fav.edit")} onClick={() => setEditing(f)}>
                <Pencil size={14} />
              </button>
              <button className="ghost sm danger" title={t("fav.remove")} onClick={() => api.favoriteRemove(f.id).then(reload)}>
                <Trash2 size={14} />
              </button>
            </div>
          ))}
        </div>
        {result && (
          <div className="notice">
            {t("fav.result", { copied: result.copied.length + result.installed.length, skipped: result.skipped.length, failed: result.failed.length })}
          </div>
        )}
        {error && <div className="err">{error}</div>}
        <div className="actions">
          <button className="ghost" onClick={onClose}>{t("common.close")}</button>
          {inst && (
            <button className="primary" disabled={busy || matchingAll === 0} onClick={apply}>
              {busy ? <span className="spinner sm" /> : <><Star size={14} className="ic" />{t("fav.apply", { n: matchingAll })}</>}
            </button>
          )}
        </div>
        </>
        )}
      </div>
      {editing && (
        <FavoriteDialog
          title={editing.name}
          kind={editing.kind}
          initialMc={editing.mcVersions}
          initialLoaders={editing.loaders}
          confirmLabel={t("common.save")}
          onSave={async (mc, loaders) => {
            await api.favoriteUpdate(editing.id, editing.name, mc, loaders);
            await reload();
          }}
          onClose={() => setEditing(null)}
        />
      )}
    </Modal>
  );
}
