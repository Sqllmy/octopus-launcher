import { useMemo, useState } from "react";
import type { VersionEntry } from "../api";
import { useTranslation } from "../i18n";
import Modal from "./Modal";

type Filter = "release" | "snapshot" | "old" | "all";

const FILTERS: Filter[] = ["release", "snapshot", "old", "all"];

function matches(v: VersionEntry, f: Filter) {
  if (f === "all") return true;
  if (f === "old") return v.type === "old_beta" || v.type === "old_alpha";
  return v.type === f;
}

/** Modal wyboru wersji Minecrafta z filtrem i wyszukiwarką. */
export default function VersionPicker({
  versions,
  error,
  current,
  onPick,
  onClose,
}: {
  versions: VersionEntry[];
  error: string | null;
  current: string;
  onPick: (id: string) => void;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const [filter, setFilter] = useState<Filter>("release");
  const [query, setQuery] = useState("");

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return versions.filter((v) => matches(v, filter) && (!q || v.id.toLowerCase().includes(q)));
  }, [versions, filter, query]);

  return (
    <Modal title={t("picker.title")} onClose={onClose}>
      <div className="picker-top">
        <div className="chips">
          {FILTERS.map((f) => (
            <button key={f} className={`chip ${filter === f ? "on" : ""}`} onClick={() => setFilter(f)}>
              {t(`picker.${f}`)}
            </button>
          ))}
        </div>
        <input autoFocus placeholder={t("common.search")} value={query} onChange={(e) => setQuery(e.target.value)} />
      </div>
      <div className="versions">
        {error && <div className="err">{t("picker.error", { error: error })}</div>}
        {filtered.map((v) => (
          <button key={v.id} className={`ver ${current === v.id ? "sel" : ""}`} onClick={() => onPick(v.id)}>
            <span>{v.id}</span>
            <small>{v.releaseTime.slice(0, 10)}</small>
          </button>
        ))}
        {!error && filtered.length === 0 && <div className="muted pad">{t("browse.noResults")}</div>}
      </div>
    </Modal>
  );
}
