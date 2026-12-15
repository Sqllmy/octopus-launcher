import { CalendarClock, Download } from "lucide-react";
import type { ModHit } from "../api";
import { useTranslation } from "../i18n";
import { cmpMcDesc, fmtCount, fmtRelative, LOADER_LABEL, parseUpdated } from "../util";
import type { Loader } from "../api";

/** Łączy metadane wariantów tego samego projektu (OctoHub): sumy loaderów/wersji, najświeższa data. */
export function mergeMeta(variants: ModHit[]): Pick<ModHit, "updated" | "loaders" | "gameVersions" | "categories"> {
  const uniq = (xs: string[]) => [...new Set(xs)];
  const newest = variants.map((v) => v.updated).filter((u) => parseUpdated(u)).sort((a, b) => (parseUpdated(b)!.getTime() - parseUpdated(a)!.getTime()))[0] ?? "";
  return {
    updated: newest,
    loaders: uniq(variants.flatMap((v) => v.loaders)),
    gameVersions: uniq(variants.flatMap((v) => v.gameVersions)),
    categories: variants.find((v) => v.categories.length > 0)?.categories ?? [],
  };
}

const loaderLabel = (l: string) => LOADER_LABEL[l as Loader] ?? l.charAt(0).toUpperCase() + l.slice(1);

/** Zwarte metadane karty wyniku: pobrania, data aktualizacji, loadery, wersje MC i kategorie. */
export default function HitMeta({ downloads, updated, loaders, gameVersions, categories, showLoaders = true }: {
  downloads: number;
  updated: string;
  loaders: string[];
  gameVersions: string[];
  categories: string[];
  showLoaders?: boolean;
}) {
  const { t, lang } = useTranslation();
  const mc = [...gameVersions].filter((v) => /^\d+\.\d+/.test(v)).sort(cmpMcDesc);
  const rel = fmtRelative(updated, lang);
  const ld = showLoaders ? loaders.filter((l) => l !== "vanilla") : [];
  const cats = categories.slice(0, 3);
  return (
    <div className="hit-meta">
      <div className="hit-stats">
        <span title={t("project.downloads")}><Download size={13} className="ic" />{fmtCount(downloads)}</span>
        {rel && <span title={t("project.updated")}><CalendarClock size={13} className="ic" />{rel}</span>}
      </div>
      {(ld.length > 0 || mc.length > 0) && (
        <div className="hit-badges">
          {mc.length > 0 && <span className="tag sm mc" title={mc.slice(0, 12).join(", ")}>{mc[0]}{mc.length > 1 ? ` +${mc.length - 1}` : ""}</span>}
          {ld.map((l) => <span key={l} className="tag sm alt">{loaderLabel(l)}</span>)}
        </div>
      )}
      {cats.length > 0 && (
        <div className="hit-badges">
          {cats.map((c) => <span key={c} className="tag sm cat">{c}</span>)}
        </div>
      )}
    </div>
  );
}
