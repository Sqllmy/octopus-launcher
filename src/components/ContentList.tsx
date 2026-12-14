import { useEffect, useMemo, useState } from "react";
import { Brush, Map as MapIcon, Puzzle, RefreshCw, Sparkles, Star, X } from "lucide-react";
import * as api from "../api";
import type { ContentFile, DirKind, Instance } from "../api";
import { useTranslation } from "../i18n";
import { fmtSize } from "../util";
import FavoriteDialog from "./FavoriteDialog";
import FavoritesModal from "./FavoritesModal";
import ModUpdatesModal from "./ModUpdatesModal";


function displayName(f: ContentFile) {
  return f.file.replace(/\.disabled$/, "").replace(/\.(jar|zip)$/i, "");
}

const DIR_KIND: Record<string, "mod" | "shader" | "resourcepack"> = { mods: "mod", shaderpacks: "shader", resourcepacks: "resourcepack" };

export default function ContentList({
  inst,
  instanceId,
  dir,
  addLabel,
  canAdd,
  refreshKey,
  onAdd,
  onChanged,
}: {
  inst: Instance;
  instanceId: string;
  dir: DirKind;
  addLabel?: string;
  canAdd: boolean;
  refreshKey: number;
  onAdd?: () => void;
  onChanged: () => void;
}) {
  const { t } = useTranslation();
  const [files, setFiles] = useState<ContentFile[]>([]);
  const [query, setQuery] = useState("");
  const [error, setError] = useState<string | null>(null);
  const readOnly = dir === "saves";
  const favKind = DIR_KIND[dir];
  const [favFor, setFavFor] = useState<ContentFile | null>(null);
  const [showFavs, setShowFavs] = useState(false);
  const [showUpd, setShowUpd] = useState(false);
  const [note, setNote] = useState<string | null>(null);

  useEffect(() => {
    api.listContent(instanceId, dir).then(setFiles).catch((e) => setError(String(e)));
  }, [instanceId, dir, refreshKey]);

  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    return files.filter((f) => !q || f.file.toLowerCase().includes(q));
  }, [files, query]);

  const toggle = async (f: ContentFile) => {
    try {
      const name = await api.toggleContent(instanceId, dir, f.file);
      setFiles((l) => l.map((x) => (x.file === f.file ? { ...x, file: name, enabled: !x.enabled } : x)));
      onChanged();
    } catch (e) {
      setError(String(e));
    }
  };

  const remove = async (f: ContentFile) => {
    try {
      await api.removeContent(instanceId, dir, f.file);
      setFiles((l) => l.filter((x) => x.file !== f.file));
      onChanged();
    } catch (e) {
      setError(String(e));
    }
  };

  const enabledCount = files.filter((f) => f.enabled).length;

  return (
    <div className="content-list">
      <div className="list-bar">
        <input placeholder={t("common.search")} value={query} onChange={(e) => setQuery(e.target.value)} />
        <span className="muted small nowrap">
          {readOnly ? `${files.length}` : t("list.enabled", { on: enabledCount, total: files.length })}
        </span>
        {dir === "mods" && inst.loader !== "vanilla" && (
          <button className="ghost" onClick={() => setShowUpd(true)}>
            <RefreshCw size={15} className="ic" />{t("upd.check")}
          </button>
        )}
        {favKind && (
          <button className="ghost" onClick={() => setShowFavs(true)}>
            <Star size={15} className="ic" />{t("fav.open")}
          </button>
        )}
        {addLabel && (
          <button className="primary" disabled={!canAdd} onClick={onAdd} title={canAdd ? "" : t("list.noMods")}>
            {addLabel}
          </button>
        )}
      </div>
      {error && <div className="err">{error}</div>}
      {note && <small className="muted">{note}</small>}
      {favFor && favKind && (
        <FavoriteDialog
          title={t("fav.addTitle", { name: displayName(favFor) })}
          kind={favKind}
          initialMc={[inst.mcVersion]}
          initialLoaders={favKind === "mod" ? [inst.loader] : ["any"]}
          onSave={async (mc, loaders) => {
            await api.favoriteAddFile(instanceId, favKind, favFor.file, displayName(favFor), mc, loaders);
            setNote(t("fav.added", { name: displayName(favFor) }));
          }}
          onClose={() => setFavFor(null)}
        />
      )}
      {showUpd && (
        <ModUpdatesModal
          instances={[inst]}
          initialIds={[inst.id]}
          onChanged={() => {
            onChanged();
            api.listContent(instanceId, dir).then(setFiles).catch(() => {});
          }}
          onClose={() => setShowUpd(false)}
        />
      )}
      {showFavs && favKind && (
        <FavoritesModal
          inst={inst}
          initialKind={favKind}
          onApplied={() => {
            onChanged();
            api.listContent(instanceId, dir).then(setFiles).catch(() => {});
          }}
          onClose={() => setShowFavs(false)}
        />
      )}
      <div className="rows panel">
        {shown.length === 0 && <div className="muted pad">{files.length === 0 ? t(`list.empty.${dir}`) : t("browse.noResults")}</div>}
        {shown.map((f) => (
          <div key={f.file} className={`row ${f.enabled ? "" : "off"}`}>
            <span className="row-icon">{f.isDir ? <MapIcon size={16} /> : dir === "mods" ? <Puzzle size={16} /> : dir === "shaderpacks" ? <Sparkles size={16} /> : <Brush size={16} />}</span>
            <span className="row-name" title={f.file}>
              {displayName(f)}
            </span>
            {!f.isDir && <small className="muted">{fmtSize(f.size)}</small>}
            {!readOnly && (
              <>
                <button
                  role="switch"
                  aria-checked={f.enabled}
                  className={`switch ${f.enabled ? "on" : ""}`}
                  onClick={() => toggle(f)}
                  title={f.enabled ? t("list.disable") : t("list.enable")}
                />
                {favKind && !f.isDir && (
                  <button className="x" title={t("fav.addShort")} onClick={() => setFavFor(f)}>
                    <Star size={14} />
                  </button>
                )}
                <button className="x" title={t("list.remove")} onClick={() => remove(f)}>
                  <X size={14} />
                </button>
              </>
            )}
          </div>
        ))}
      </div>
    </div>
  );
}
