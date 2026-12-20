import { useState, type ReactNode } from "react";
import { RefreshCw, Star } from "lucide-react";
import logo from "../assets/Octopus_logo.png";
import type { Instance } from "../api";
import { useTranslation } from "../i18n";
import { useInstanceGroups } from "../useInstanceGroups";
import FavoritesModal from "./FavoritesModal";
import InstanceList from "./InstanceList";
import ModUpdatesModal from "./ModUpdatesModal";
import type { Phase } from "./TopBar";

/** Widok Master-Detail: lista instancji z grupami po lewej, szczegóły wybranej instancji po prawej. */
export default function InstancesView({
  instances,
  selectedId,
  playingId,
  phase,
  groupVersions,
  onSelect,
  onNew,
  onRefresh,
  updCounts,
  onUpdCount,
  renderDetail,
}: {
  instances: Instance[];
  selectedId: string | null;
  playingId: string | null;
  phase: Phase;
  groupVersions: boolean;
  onSelect: (id: string) => void;
  onNew: () => void;
  onRefresh: () => void;
  updCounts: Record<string, number>;
  onUpdCount: (id: string, n: number) => void;
  renderDetail: (inst: Instance, groups: ReturnType<typeof useInstanceGroups>) => ReactNode;
}) {
  const { t } = useTranslation();
  const [favs, setFavs] = useState(false);
  const [upd, setUpd] = useState(false);
  const groups = useInstanceGroups();
  const current = instances.find((i) => i.id === selectedId) ?? instances[0] ?? null;

  if (instances.length === 0) {
    return (
      <div className="page">
        <div className="empty welcome panel">
          <div className="welcome-glow" />
          <div className="empty-icon"><img src={logo} alt="" draggable={false} /></div>
          <h2>{t("inst.emptyTitle")}</h2>
          <p className="muted">{t("inst.emptyText")}</p>
          <button className="primary" onClick={onNew}>+ {t("inst.createFirst")}</button>
        </div>
      </div>
    );
  }

  return (
    <div className="md-layout">
      <div className="md-master">
        <InstanceList
          instances={instances}
          selectedId={current?.id ?? null}
          playingId={playingId}
          running={phase === "running"}
          groupVersions={groupVersions}
          updCounts={updCounts}
          data={groups.data}
          onData={groups.update}
          onSelect={onSelect}
          onNew={onNew}
        />
        <div className="im-foot">
          <button className="ghost sm" title={t("fav.title")} onClick={() => setFavs(true)}><Star size={14} className="ic" /><span className="im-foot-lbl">{t("fav.title")}</span></button>
          <button className="ghost sm" title={t("upd.globalButton")} onClick={() => setUpd(true)}><RefreshCw size={14} className="ic" /><span className="im-foot-lbl">{t("upd.globalButton")}</span></button>
        </div>
      </div>
      <div className="md-detail">{current && renderDetail(current, groups)}</div>
      {favs && <FavoritesModal inst={null} instances={instances} onCreatedInstance={onRefresh} onApplied={onRefresh} onClose={() => { setFavs(false); onRefresh(); }} />}
      {upd && <ModUpdatesModal instances={instances} initialIds={instances.map((i) => i.id)} onChanged={onRefresh} onCounts={onUpdCount} onClose={() => setUpd(false)} />}
    </div>
  );
}
