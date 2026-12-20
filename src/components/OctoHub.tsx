import { useCallback, useEffect, useRef, useState } from "react";
import { CheckCircle2, Clock, Package, Puzzle } from "lucide-react";
import * as api from "../api";
import type { ContentKind, HubItem, HubStatus, Instance, ModHit, ModSource, Sort, VersionEntry } from "../api";
import { useTranslation } from "../i18n";
import { LOADER_LABEL } from "../util";
import { useQueue } from "../queue";
import CustomSelect from "./CustomSelect";
import FilterBar from "./FilterBar";
import ProjectView from "./ProjectView";
import HitMeta, { mergeMeta } from "./HitMeta";

const KINDS: ContentKind[] = ["modpack", "mod", "shader", "resourcepack"];
const SOURCES: (ModSource | "all")[] = ["all", "modrinth", "curseforge", "ftb"];
const PAGE = 24;
const SRC_LABEL: Record<ModSource, string> = { modrinth: "Modrinth", curseforge: "CurseForge", ftb: "FTB" };

type State = { phase: "queued" } | { phase: "busy" } | { phase: "done"; text: string } | { phase: "error"; text: string };

function SourceBadges({ sources, active, onPick }: { sources: ModSource[]; active?: ModSource; onPick?: (s: ModSource) => void }) {
  return (
    <span className="src-badges">
      {sources.map((s) =>
        onPick ? (
          <button key={s} className={`src-badge ${s} ${active === s ? "on" : ""}`} onClick={(e) => { e.stopPropagation(); onPick(s); }}>{SRC_LABEL[s]}</button>
        ) : (
          <span key={s} className={`src-badge ${s}`}>{SRC_LABEL[s]}</span>
        ),
      )}
    </span>
  );
}

/** OctoHub (eksperymentalny): jedno wyszukiwanie w Modrinth, CurseForge i FTB z łączeniem duplikatów. */
export default function OctoHub({
  instances,
  instanceId,
  kind,
  onKind,
  onInstance,
  onInstalled,
  onModpack,
}: {
  kind: ContentKind;
  onKind: (k: ContentKind) => void;
  instances: Instance[];
  instanceId: string | null;
  onInstance: (id: string) => void;
  onInstalled: () => void;
  onModpack: (i: Instance) => void;
}) {
  const { t } = useTranslation();
  const queue = useQueue();
  const setKind = onKind;
  const [query, setQuery] = useState("");
  const [debounced, setDebounced] = useState("");
  const [mc, setMc] = useState("");
  const [loader, setLoader] = useState("");
  const [source, setSource] = useState<ModSource | "all">("all");
  const [sort, setSort] = useState<Sort>("relevance");
  const [cats, setCats] = useState<string[]>([]);
  const [versions, setVersions] = useState<VersionEntry[]>([]);
  const [items, setItems] = useState<HubItem[]>([]);
  const [statuses, setStatuses] = useState<HubStatus[]>([]);
  const [page, setPage] = useState(0);
  const [more, setMore] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [open, setOpen] = useState<{ item: HubItem; source: ModSource } | null>(null);
  const [states, setStates] = useState<Record<string, State>>({});
  const reqRef = useRef(0);
  const resultsRef = useRef<HTMLDivElement>(null);
  const sentinelRef = useRef<HTMLDivElement>(null);

  const isPack = kind === "modpack";
  const modKind = kind === "mod";
  const loaderKind = kind === "mod" || kind === "modpack";
  const inst = instances.find((i) => i.id === instanceId) ?? null;

  useEffect(() => {
    api.getVersions().then(setVersions).catch(() => {});
  }, []);
  useEffect(() => {
    const id = window.setTimeout(() => setDebounced(query), 350);
    return () => window.clearTimeout(id);
  }, [query]);
  useEffect(() => {
    setCats([]);
    if (!loaderKind) setLoader("");
    // FTB ma tylko modpacki – po przejściu na inny typ wracamy do „Wszystkich źródeł” zamiast pustej listy
    if (kind !== "modpack") setSource((s) => (s === "ftb" ? "all" : s));
  }, [kind, loaderKind]);
  // kategorie (tagi) działają tylko w Modrinth – wybór samego FTB czyści je, żeby nie dawały pustych wyników
  useEffect(() => {
    if (source === "ftb" || source === "curseforge") setCats((c) => (c.length ? [] : c));
  }, [source]);

  const fetchPage = useCallback(
    (p: number) => api.octohubSearch(kind, debounced, mc, loaderKind ? loader : "", cats, sort, source, p, PAGE),
    [kind, debounced, mc, loader, loaderKind, cats, sort, source],
  );

  // nowe filtry = nowe wyszukiwanie od pierwszej strony; starsze odpowiedzi są ignorowane
  useEffect(() => {
    const id = ++reqRef.current;
    setLoading(true);
    setError(null);
    // zmiana filtrów zawsze zaczyna od pierwszej strony i nie pokazuje starych wyników
    setItems([]);
    setPage(0);
    setMore(false);
    fetchPage(0)
      .then((r) => {
        if (reqRef.current !== id) return;
        setItems(r.items);
        setStatuses(r.statuses);
        setPage(0);
        setMore(r.statuses.some((s) => s.state === "ok" && s.count >= PAGE));
      })
      .catch((e) => reqRef.current === id && (setItems([]), setStatuses([]), setError(String(e))))
      .finally(() => reqRef.current === id && setLoading(false));
  }, [fetchPage]);

  const loadMore = async () => {
    const id = ++reqRef.current;
    setLoading(true);
    try {
      const r = await fetchPage(page + 1);
      if (reqRef.current !== id) return;
      setItems((cur) => {
        const seen = new Set(cur.flatMap((i) => i.variants.map((v) => `${v.source}:${v.projectId}`)));
        return [...cur, ...r.items.filter((i) => !i.variants.some((v) => seen.has(`${v.source}:${v.projectId}`)))];
      });
      setStatuses(r.statuses);
      setPage((p) => p + 1);
      setMore(r.statuses.some((s) => s.state === "ok" && s.count >= PAGE));
    } catch (e) {
      if (reqRef.current === id) setError(String(e));
    } finally {
      if (reqRef.current === id) setLoading(false);
    }
  };

  // doczytywanie po dojechaniu do końca listy
  useEffect(() => {
    const root = resultsRef.current;
    const target = sentinelRef.current;
    if (!root || !target || !more || loading || items.length === 0 || !("IntersectionObserver" in window)) return;
    const io = new IntersectionObserver((e) => e[0]?.isIntersecting && loadMore(), { root, rootMargin: "400px" });
    io.observe(target);
    return () => io.disconnect();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [more, loading, items.length]);


  const reset = () => {
    setQuery("");
    setMc("");
    setLoader("");
    setSource("all");
    setSort("relevance");
    setCats([]);
  };
  const dirty = !!query || !!mc || !!loader || source !== "all" || sort !== "relevance" || cats.length > 0;

  const blocked = !isPack && !inst;
  const install = (h: ModHit) => {
    const key = `${h.source}:${h.projectId}`;
    setStates((s) => ({ ...s, [key]: { phase: "queued" } }));
    void queue.enqueue({
      title: h.title,
      onStart: () => setStates((s) => ({ ...s, [key]: { phase: "busy" } })),
      run: async () => {
        try {
          if (isPack) {
            const created = await api.installModpack(h.source, h.projectId, undefined, h.iconUrl);
            onModpack(created);
            setStates((s) => ({ ...s, [key]: { phase: "done", text: t("project.instanceCreated") } }));
          } else if (inst) {
            const r = await api.installContent(h.source, kind, inst.id, h.projectId);
            const deps = r.installed.length - 1;
            setStates((s) => ({ ...s, [key]: { phase: "done", text: deps > 0 ? t("project.installedDeps", { n: deps }) : t("project.installed") } }));
            onInstalled();
          }
        } catch (e) {
          setStates((s) => ({ ...s, [key]: { phase: "error", text: String(e) } }));
        }
      },
    });
  };

  if (open) {
    const variant = open.item.variants.find((v) => v.source === open.source) ?? open.item.primary;
    return (
      <div className="browser hub-detail">
        {open.item.variants.length > 1 && (
          <div className="hub-switch panel">
            <span className="muted small">{t("hub.activeSource")}</span>
            <SourceBadges sources={open.item.variants.map((v) => v.source)} active={open.source} onPick={(s) => setOpen({ item: open.item, source: s })} />
          </div>
        )}
        <ProjectView
          key={`${variant.source}:${variant.projectId}`}
          hit={variant}
          kind={kind}
          instances={instances}
          instanceId={instanceId}
          onInstance={onInstance}
          onBack={() => setOpen(null)}
          onInstalled={onInstalled}
          onModpack={onModpack}
        />
      </div>
    );
  }

  const problems = statuses.filter((s) => s.state !== "ok");

  return (
    <div className="browser">
      <section className="results-col">
        <div className="bb-bar panel">
          <div className="tb-row">
            <div className="kind-tabs">
              {KINDS.map((k) => (
                <button key={k} className={kind === k ? "on" : ""} onClick={() => setKind(k)}>{t(`kind.${k}`)}</button>
              ))}
            </div>
          </div>
          <FilterBar
            kind={kind}
            query={query}
            onQuery={setQuery}
            versions={versions}
            mc={mc}
            onMc={setMc}
            mcEmptyLabel={t("hub.anyVersion")}
            loader={loader}
            onLoader={setLoader}
            loaderEmptyLabel={t("hub.anyLoader")}
            sort={sort}
            onSort={setSort}
            source={source}
            onSource={setSource}
            sources={SOURCES}
            cats={cats}
            onCats={setCats}
            dirty={dirty}
            onReset={reset}
            extra={
              !isPack ? (
                <CustomSelect className="tb-select" title={t("browse.targetInstance")} value={instanceId ?? ""} onChange={(e) => onInstance(e.target.value)}>
                  {instances.length === 0 && <option value="">{t("browse.noInstances")}</option>}
                  {instances.map((i) => (
                    <option key={i.id} value={i.id}>{i.icon} {i.name} · {i.mcVersion}{modKind ? ` · ${LOADER_LABEL[i.loader]}` : ""}</option>
                  ))}
                </CustomSelect>
              ) : null
            }
          />
          {statuses.length > 0 && (
            <div className="hub-status">
              {statuses.map((s) => (
                <span key={s.source} className={`hub-st ${s.state}`} title={s.message ?? ""}>
                  <i />{SRC_LABEL[s.source]}: {s.state === "ok" ? t("hub.status.ok", { n: s.count }) : s.state === "skipped" ? t(s.source === "ftb" && kind !== "modpack" ? "hub.status.ftbPacksOnly" : cats.length > 0 ? "hub.status.catsOnlyModrinth" : "hub.status.skipped") : t("hub.status.error")}
                </span>
              ))}
            </div>
          )}
        </div>

        <div className="results" ref={resultsRef}>
          {blocked && <div className="notice panel">{t("browse.noInstance")}</div>}
          {error && <div className="notice panel err">{error}</div>}
          {problems.some((p) => p.state === "error") && items.length > 0 && <small className="muted hub-partial">{t("hub.partial")}</small>}
          <div className="hit-grid">
            {items.map((it) => {
              const h = it.primary;
              const st = states[`${h.source}:${h.projectId}`];
              return (
                <article key={it.key} className="hit panel clickable" role="button" tabIndex={0} onClick={() => setOpen({ item: it, source: h.source })} onKeyDown={(e) => e.key === "Enter" && setOpen({ item: it, source: h.source })}>
                  <div className="hit-top">
                    {it.iconUrl ? <img src={it.iconUrl} alt="" loading="lazy" /> : <div className="hit-ph">{isPack ? <Package size={26} /> : <Puzzle size={26} />}</div>}
                    <div className="hit-info">
                      <b title={it.title}>{it.title}</b>
                      <small className="muted hit-author">{it.author}</small>
                      <p>{it.description}</p>
                      <HitMeta downloads={it.downloads} {...mergeMeta(it.variants)} showLoaders={kind === "mod" || isPack} />
                      <SourceBadges sources={it.sources} />
                      {st?.phase === "error" && <small className="bad-text">{st.text}</small>}
                    </div>
                  </div>
                  <div className="hit-actions">
                    <button
                      className={`primary sm ${st?.phase === "done" ? "done" : ""}`}
                      disabled={blocked || st?.phase === "busy" || st?.phase === "queued" || st?.phase === "done"}
                      onClick={(e) => { e.stopPropagation(); install(h); }}
                    >
                      {st?.phase === "busy" ? <span className="spinner sm" /> : st?.phase === "queued" ? <><Clock size={14} className="ic" />{t("queue.queued")}</> : st?.phase === "done" ? <><CheckCircle2 size={14} className="ic" />{st.text}</> : isPack ? t("project.createInstance") : t("project.install")}
                    </button>
                  </div>
                </article>
              );
            })}
          </div>
          {loading && <div className="muted pad">{t("browse.searching")}</div>}
          {!loading && !error && items.length === 0 && (
            <div className="empty-filter panel">
              <b>{mc || loader ? t("browse.noMatchFilters") : t("browse.noResults")}</b>
              {(mc || loader) && <small className="muted">{t("browse.noMatchHint", { v: [mc, loader && (loader === "neoforge" ? "NeoForge" : loader[0].toUpperCase() + loader.slice(1))].filter(Boolean).join(" + ") })}</small>}
              {dirty && <button className="ghost sm" onClick={reset}>{t("browse.resetFilters")}</button>}
            </div>
          )}
          <div ref={sentinelRef} className="scroll-sentinel" />
          {!loading && more && items.length > 0 && !("IntersectionObserver" in window) && <button className="ghost load-more" onClick={loadMore}>{t("common.loadMore")}</button>}
        </div>
      </section>
    </div>
  );
}
