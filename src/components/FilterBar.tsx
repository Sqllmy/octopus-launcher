import type { ReactNode } from "react";
import { Search, X } from "lucide-react";
import type { ContentKind, ModSource, Sort, VersionEntry } from "../api";
import { useTranslation } from "../i18n";
import { CATEGORIES } from "../categories";
import CustomSelect from "./CustomSelect";
import McVersionSelect from "./McVersionSelect";

export const SORTS: Sort[] = ["relevance", "downloads", "updated"];
const LOADERS = ["fabric", "neoforge", "forge", "quilt"];
const SRC_LABEL: Record<ModSource, string> = { modrinth: "Modrinth", curseforge: "CurseForge", ftb: "FTB" };

/** Wspólny pasek filtrów OctoHub i przeglądarki treści: wyszukiwarka, wersja MC, loader, sortowanie, źródło, reset i kategorie. */
export default function FilterBar({
  kind,
  query,
  onQuery,
  versions,
  mc,
  onMc,
  mcEmptyLabel,
  loader,
  onLoader,
  loaderEmptyLabel,
  hideQuilt,
  sort,
  onSort,
  source,
  onSource,
  sources,
  cats,
  onCats,
  catsAllowed = true,
  disabled,
  dirty,
  onReset,
  extra,
}: {
  kind: ContentKind;
  query: string;
  onQuery: (q: string) => void;
  versions: VersionEntry[];
  mc: string;
  onMc: (v: string) => void;
  mcEmptyLabel: string;
  loader: string;
  onLoader: (v: string) => void;
  loaderEmptyLabel: string;
  hideQuilt?: boolean;
  sort: Sort;
  onSort: (s: Sort) => void;
  /** Lista źródeł i wybór – tylko w OctoHub. */
  source?: ModSource | "all";
  onSource?: (s: ModSource | "all") => void;
  sources?: (ModSource | "all")[];
  cats: string[];
  onCats: (c: string[]) => void;
  catsAllowed?: boolean;
  disabled?: boolean;
  dirty: boolean;
  onReset: () => void;
  extra?: ReactNode;
}) {
  const { t } = useTranslation();
  const loaderOn = kind === "mod" || kind === "modpack"; // shadery i paczki zasobów nie mają loadera
  return (
    <div className="filter-bar">
      <div className="tb-row filter-row">
        <label className="search-box">
          <Search size={14} className="ic" />
          <input placeholder={t("browse.search", { kind: t(`kind.${kind}`).toLowerCase() })} value={query} disabled={disabled} spellCheck={false} onChange={(e) => onQuery(e.target.value)} />
          {query && (
            <button type="button" className="search-clear" onClick={() => onQuery("")} aria-label={t("common.clear")} title={t("common.clear")}>
              <X size={14} />
            </button>
          )}
        </label>
        <McVersionSelect className="tb-select" title={t("browse.mcVersion")} versions={versions} value={mc} onChange={onMc} emptyLabel={mcEmptyLabel} />
        <CustomSelect className="tb-select" title={loaderOn ? t("browse.loader") : t("hub.loaderModsOnly")} disabled={!loaderOn} value={loaderOn ? loader : ""} onChange={(e) => onLoader(e.target.value)}>
          <option value="">{loaderEmptyLabel}</option>
          {LOADERS.filter((l) => !(hideQuilt && l === "quilt")).map((l) => (
            <option key={l} value={l}>{l === "neoforge" ? "NeoForge" : l[0].toUpperCase() + l.slice(1)}</option>
          ))}
        </CustomSelect>
        <CustomSelect className="tb-select" title={t("browse.sort")} value={sort} onChange={(e) => onSort(e.target.value as Sort)}>
          {SORTS.map((s) => (
            <option key={s} value={s}>{t(`sort.${s}`)}</option>
          ))}
        </CustomSelect>
        {sources && onSource && (
          <CustomSelect className="tb-select" title={t("browse.source")} value={source ?? "all"} onChange={(e) => onSource(e.target.value as ModSource | "all")}>
            {sources.map((s) => (
              <option key={s} value={s}>{s === "all" ? t("hub.allSources") : SRC_LABEL[s]}</option>
            ))}
          </CustomSelect>
        )}
        {extra}
        <button className="ghost sm" disabled={!dirty} onClick={onReset}>
          <X size={13} className="ic" />{t("browse.resetFilters")}
        </button>
      </div>
      <div className="tb-row chips-row">
        {catsAllowed ? (
          <div className="chip-wrap">
            {CATEGORIES[kind].map((c) => (
              <button key={c} className={`chip ${cats.includes(c) ? "on" : ""}`} onClick={() => onCats(cats.includes(c) ? cats.filter((x) => x !== c) : [...cats, c])}>
                {t(`cat.${c}`)}
              </button>
            ))}
          </div>
        ) : (
          <small className="muted">{t("browse.catsModrinthOnly")}</small>
        )}
        {cats.length > 0 && (
          <button className="ghost sm" onClick={() => onCats([])}>
            <X size={13} className="ic" />{t("browse.clearTags")}
          </button>
        )}
      </div>
    </div>
  );
}
