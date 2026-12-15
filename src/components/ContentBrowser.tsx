import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { CheckCircle2, Clock, Package, Puzzle, Star } from "lucide-react";
import * as api from "../api";
import type { ContentKind, Instance, ModHit, ModSource, Settings, Sort, VersionEntry } from "../api";
import { useTranslation } from "../i18n";
import { LOADER_LABEL } from "../util";
import { useQueue } from "../queue";
import FavoriteDialog from "./FavoriteDialog";
import ProjectView from "./ProjectView";
import HitMeta from "./HitMeta";
import CustomSelect from "./CustomSelect";
import FilterBar from "./FilterBar";

const KINDS: ContentKind[] = ["mod", "modpack", "shader", "resourcepack"];


type State = { phase: "queued" } | { phase: "busy" } | { phase: "done"; text: string } | { phase: "error"; text: string };

export default function ContentBrowser({
  instances,
  instanceId,
  kind,
  settings,
  onKind,
  onInstance,
  onInstalled,
  onModpack,
}: {
  instances: Instance[];
  instanceId: string | null;
  kind: ContentKind;
  settings: Settings;
  onKind: (k: ContentKind) => void;
  onInstance: (id: string) => void;
  onInstalled: () => void;
  onModpack: (i: Instance) => void;
}) {
  const { t } = useTranslation();
  const queue = useQueue();
  const [source, setSource] = useState<ModSource>("modrinth");
  const [openHit, setOpenHit] = useState<ModHit | null>(null);
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<Sort>("downloads");
  const [cats, setCats] = useState<string[]>([]);
  const [mcPick, setMcPick] = useState(""); // "" = wersja instancji
  const [loaderPick, setLoaderPick] = useState(""); // "" = loader instancji
  const [versions, setVersions] = useState<VersionEntry[]>([]);
  const [hits, setHits] = useState<ModHit[]>([]);
  const [loading, setLoading] = useState(false);
  const [more, setMore] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const resultsRef = useRef<HTMLDivElement>(null);
  const sentinelRef = useRef<HTMLDivElement>(null);
  const pageRef = useRef(24);
  const requestIdRef = useRef(0);
  const [pageSize, setPageSize] = useState(0); // 0 = jeszcze nie zmierzono
  const [loadFailed, setLoadFailed] = useState(false);
  const [favHit, setFavHit] = useState<ModHit | null>(null);
  const [favNote, setFavNote] = useState<string | null>(null);
  const [cfBuiltin, setCfBuiltin] = useState(false);
  const [zipPath, setZipPath] = useState("");
  const [zipState, setZipState] = useState<State | null>(null);
  const [states, setStates] = useState<Record<string, State>>({});

  useEffect(() => {
    api.getVersions().then(setVersions).catch(() => {});
  }, []);
  useEffect(() => {
    api.cfBuiltin().then(setCfBuiltin).catch(() => {});
  }, []);
  const cfOk = cfBuiltin || !!settings.curseforgeKey.trim();

  const inst = instances.find((i) => i.id === instanceId) ?? null;
  const isPack = kind === "modpack";
  const blocked =
    (!isPack && !inst) ||
    (kind === "mod" && inst?.loader === "vanilla") ||
    (source === "curseforge" && !cfOk) ||
    pageSize === 0;
  const catsAllowed = source === "modrinth";

  useEffect(() => {
    setCats([]);
    setLoaderPick("");
    setHits([]);
    setMore(false);
    setError(null);
  }, [kind, source]);
  useEffect(() => {
    if (source === "ftb" && !isPack) setSource("modrinth");
  }, [source, isPack]);

  const mc = isPack ? mcPick : (mcPick || (inst?.mcVersion ?? ""));
  const loader = kind === "mod" ? (loaderPick || (inst?.loader ?? "")) : isPack ? loaderPick : "";
  const filtersDirty = cats.length > 0 || !!mcPick || !!loaderPick || sort !== "downloads" || !!query;
  const resetFilters = () => {
    setCats([]);
    setMcPick("");
    setLoaderPick("");
    setSort("downloads");
    setQuery("");
  };

  const run = useCallback(
    (offset: number) => api.searchContent(source, kind, query, mc, loader, catsAllowed ? cats : [], sort, offset, pageRef.current),
    [source, kind, query, mc, loader, cats, sort, catsAllowed],
  );

  useEffect(() => {
    if (blocked) {
      setHits([]);
      setError(null);
      setLoading(false);
      return;
    }
    // Każde zapytanie dostaje kolejny identyfikator; wynik starszego (lub anulowanego,
    // np. po podwójnym renderze StrictMode) nigdy nie nadpisuje stanu nowszego.
    const id = ++requestIdRef.current;
    const live = () => requestIdRef.current === id;
    setError(null);
    setLoading(true);
    setHits([]); // filtry zmienione: nie pokazuj starych wyników, zaczynamy od offsetu 0
    setMore(false);
    const t = setTimeout(() => {
      run(0)
        .then((h) => live() && (setHits(h), setError(null), setLoadFailed(false), setMore(h.length >= pageRef.current)))
        .catch((e) => live() && (setHits([]), setError(String(e))))
        .finally(() => live() && setLoading(false));
    }, 350);
    return () => {
      clearTimeout(t);
      if (live()) requestIdRef.current++; // unieważnij zapytanie w locie
    };
  }, [run, blocked]);

  // liczba kolumn z szerokości kontenera → pełne rzędy + 1 rząd zapasu (min. 21)
  useEffect(() => {
    const el = resultsRef.current;
    if (!el) return;
    const calc = () => {
      const w = el.clientWidth;
      const h = el.clientHeight || window.innerHeight;
      const cols = Math.max(1, Math.floor((w + 12) / (300 + 12)));
      const rows = Math.ceil(h / 120) + 1;
      const cap = source === "curseforge" ? 50 : 96;
      let n = Math.max(21, cols * rows);
      n = Math.min(cap, Math.ceil(n / cols) * cols);
      if (n > cap) n = Math.floor(cap / cols) * cols || cols;
      pageRef.current = n;
      setPageSize((p) => (p === 0 ? n : p)); // pierwsze zapytanie dopiero po zmierzeniu
    };
    calc();
    const ro = new ResizeObserver(calc);
    ro.observe(el);
    return () => ro.disconnect();
  }, [source, openHit]);

  const loadMore = async () => {
    const id = ++requestIdRef.current;
    const live = () => requestIdRef.current === id;
    setError(null);
    setLoading(true);
    try {
      const h = await run(hits.length);
      if (!live()) return;
      setHits((l) => [...l, ...h]);
      setMore(h.length >= pageRef.current);
      setLoadFailed(false);
      setError(null);
    } catch (e) {
      if (!live()) return;
      setError(String(e));
      setLoadFailed(true);
    } finally {
      if (live()) setLoading(false);
    }
  };

  const install = (h: ModHit) => {
    const key = `${h.source}:${h.projectId}`;
    setStates((s) => ({ ...s, [key]: { phase: "queued" } }));
    void queue.enqueue({
      title: h.title,
      onStart: () => setStates((s) => ({ ...s, [key]: { phase: "busy" } })),
      run: () => doInstall(h, key),
    });
  };

  const doInstall = async (h: ModHit, key: string) => {
    try {
      if (isPack) {
        const created = await api.installModpack(h.source, h.projectId, undefined, h.iconUrl);
        onModpack(created);
        setStates((s) => ({ ...s, [key]: { phase: "done", text: t("project.instanceCreated") } }));
      } else if (inst) {
        const r = await api.installContent(h.source, kind, inst.id, h.projectId);
        const deps = r.installed.length - 1;
        setStates((s) => ({
          ...s,
          [key]: { phase: "done", text: deps > 0 ? t("project.installedDeps", { n: deps }) : t("project.installed") },
        }));
        onInstalled();
      }
    } catch (e) {
      setStates((s) => ({ ...s, [key]: { phase: "error", text: String(e) } }));
    }
  };

  // infinite scroll: doczytuj, gdy znacznik na dole listy wejdzie w widok
  useEffect(() => {
    const root = resultsRef.current;
    const target = sentinelRef.current;
    if (!root || !target || !more || loading || loadFailed || hits.length === 0 || !("IntersectionObserver" in window)) return;
    const io = new IntersectionObserver(
      (e) => {
        if (e[0]?.isIntersecting) loadMore();
      },
      { root, rootMargin: "400px" },
    );
    io.observe(target);
    return () => io.disconnect();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [more, loading, loadFailed, hits.length]);

  const importZip = useCallback(
    (path: string) => {
      setZipState({ phase: "queued" });
      void queue.enqueue({
        title: path.split(/[\\/]/).pop() ?? "modpack.zip",
        onStart: () => setZipState({ phase: "busy" }),
        run: async () => {
          try {
            const created = await api.installModpackZip(path.trim());
            onModpack(created);
            setZipState({ phase: "done", text: t("project.instanceCreated") });
            setZipPath("");
          } catch (e) {
            setZipState({ phase: "error", text: String(e) });
          }
        },
      });
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [onModpack, queue.enqueue],
  );

  // przeciągnięcie pliku .zip na okno = import modpacka CurseForge
  useEffect(() => {
    if (!isPack) return;
    const un = listen<{ paths: string[] }>("tauri://drag-drop", (e) => {
      const p = e.payload.paths?.find((x) => /\.zip$/i.test(x));
      if (p) importZip(p);
    });
    return () => {
      un.then((f) => f());
    };
  }, [isPack, importZip]);



  let notice: string | null = null;
  if (!isPack && !inst) notice = t("browse.noInstance");
  else if (kind === "mod" && inst?.loader === "vanilla") notice = t("browse.vanillaNoMods", { name: inst.name });
  else if (source === "curseforge" && !cfOk) notice = t("browse.needCfKey");

  if (openHit) {
    return (
      <ProjectView
        hit={openHit}
        kind={kind}
        instances={instances}
        instanceId={instanceId}
        onInstance={onInstance}
        onBack={() => setOpenHit(null)}
        onInstalled={onInstalled}
        onModpack={onModpack}
      />
    );
  }

  return (
    <div className="browser">
      <section className="results-col">
        <div className="bb-bar panel">
          <div className="tb-row">
            <div className="kind-tabs">
              {KINDS.map((k) => (
                <button key={k} className={kind === k ? "on" : ""} onClick={() => onKind(k)}>
                  {t(`kind.${k}`)}
                </button>
              ))}
            </div>
            <div className="seg src-seg" role="group" aria-label={t("browse.source")}>
              <button className={source === "modrinth" ? "on" : ""} onClick={() => setSource("modrinth")}>
                Modrinth
              </button>
              <button className={source === "curseforge" ? "on" : ""} onClick={() => setSource("curseforge")}>
                CurseForge
              </button>
              {isPack && (
                <button className={source === "ftb" ? "on" : ""} onClick={() => setSource("ftb")}>
                  FTB
                </button>
              )}
            </div>
          </div>

          <FilterBar
            kind={kind}
            query={query}
            onQuery={setQuery}
            versions={versions}
            mc={mcPick}
            onMc={setMcPick}
            mcEmptyLabel={isPack ? t("hub.anyVersion") : t("browse.mcAuto", { v: inst?.mcVersion ?? "—" })}
            loader={loaderPick}
            onLoader={setLoaderPick}
            loaderEmptyLabel={isPack ? t("hub.anyLoader") : t("browse.loaderAuto", { v: inst ? LOADER_LABEL[inst.loader] : "—" })}
            hideQuilt={source !== "modrinth"}
            sort={sort}
            onSort={setSort}
            cats={cats}
            onCats={setCats}
            catsAllowed={catsAllowed}
            disabled={blocked}
            dirty={filtersDirty}
            onReset={resetFilters}
            extra={
              isPack ? (
                <small className="muted tb-note">{t("browse.packCreatesInstance")}</small>
              ) : (
                <CustomSelect className="tb-select" title={t("browse.targetInstance")} value={instanceId ?? ""} onChange={(e) => onInstance(e.target.value)}>
                  {instances.length === 0 && <option value="">{t("browse.noInstances")}</option>}
                  {instances.map((i) => (
                    <option key={i.id} value={i.id}>
                      {i.icon} {i.name} · {i.mcVersion}
                      {kind === "mod" ? ` · ${LOADER_LABEL[i.loader]}` : ""}
                    </option>
                  ))}
                </CustomSelect>
              )
            }
          />
        </div>

        {isPack && (
          <div className="zip-import panel">
            <span className="muted"><Package size={15} className="ic" />{t("browse.zipHint")}</span>
            <input value={zipPath} placeholder="/…/modpack.zip" spellCheck={false} onChange={(e) => setZipPath(e.target.value)} />
            <button className="ghost sm" disabled={!zipPath.trim() || zipState?.phase === "busy" || zipState?.phase === "queued"} onClick={() => importZip(zipPath)}>
              {zipState?.phase === "busy" ? <span className="spinner sm" /> : zipState?.phase === "queued" ? <Clock size={14} /> : t("browse.zipImport")}
            </button>
            {zipState?.phase === "done" && <small><CheckCircle2 size={13} className="ic" />{zipState.text}</small>}
            {zipState?.phase === "error" && <small className="bad-text">{zipState.text}</small>}
          </div>
        )}

        {favNote && <small className="muted">{favNote}</small>}
        {favHit && (
          <FavoriteDialog
            title={t("fav.addTitle", { name: favHit.title })}
            kind={kind as "mod" | "shader" | "resourcepack"}
            initialMc={inst ? [inst.mcVersion] : []}
            initialLoaders={kind === "mod" ? (inst && inst.loader !== "vanilla" ? [inst.loader] : []) : ["any"]}
            onSave={async (mc, loaders) => {
              await api.favoriteAddProject(favHit.source, kind, favHit.projectId, favHit.title, favHit.iconUrl ?? null, mc, loaders);
              setFavNote(t("fav.added", { name: favHit.title }));
            }}
            onClose={() => setFavHit(null)}
          />
        )}
        <div className="results" ref={resultsRef}>
          {notice && <div className="notice panel">{notice}</div>}
          {error && <div className="notice panel err">{error}</div>}
          <div className="hit-grid">
            {hits.map((h) => {
              const st = states[`${h.source}:${h.projectId}`];
              return (
                <article
                  key={`${h.source}:${h.projectId}`}
                  className="hit panel clickable"
                  role="button"
                  tabIndex={0}
                  onClick={() => setOpenHit(h)}
                  onKeyDown={(e) => e.key === "Enter" && setOpenHit(h)}
                >
                  <div className="hit-top">
                  {h.iconUrl ? <img src={h.iconUrl} alt="" loading="lazy" /> : <div className="hit-ph">{isPack ? <Package size={26} /> : <Puzzle size={26} />}</div>}
                  <div className="hit-info">
                    <b title={h.title}>{h.title}</b>
                    <small className="muted hit-author">{h.author}</small>
                    <p>{h.description}</p>
                    <HitMeta downloads={h.downloads} updated={h.updated} loaders={h.loaders} gameVersions={h.gameVersions} categories={h.categories} showLoaders={kind === "mod" || isPack} />
                    {st?.phase === "error" && <small className="bad-text">{st.text}</small>}
                  </div>
                  </div>
                  <div className="hit-actions">
                  {!isPack && (
                    <button
                      className="ghost sm fav-btn"
                      title={t("fav.addShort")}
                      onClick={(e) => {
                        e.stopPropagation();
                        setFavHit(h);
                      }}
                    >
                      <Star size={15} />
                    </button>
                  )}
                  <button
                    className={`primary sm ${st?.phase === "done" ? "done" : ""}`}
                    disabled={st?.phase === "busy" || st?.phase === "queued" || st?.phase === "done"}
                    onClick={(e) => {
                      e.stopPropagation();
                      install(h);
                    }}
                  >
                    {st?.phase === "busy" ? (
                      <span className="spinner sm" />
                    ) : st?.phase === "queued" ? (
                      <>
                        <Clock size={14} className="ic" />
                        {t("queue.queued")}
                      </>
                    ) : st?.phase === "done" ? (
                      <>
                        <CheckCircle2 size={14} className="ic" />
                        {st.text}
                      </>
                    ) : isPack ? (
                      t("project.createInstance")
                    ) : (
                      t("project.install")
                    )}
                  </button>
                  </div>
                </article>
              );
            })}
          </div>
          {loading && <div className="muted pad">{t("browse.searching")}</div>}
          {!loading && !blocked && !error && hits.length === 0 && (
            <div className="empty-filter panel">
              <b>{mc || loader ? t("browse.noMatchFilters") : t("browse.noResults")}</b>
              {(mc || loader) && <small className="muted">{t("browse.noMatchHint", { v: [mc, loader && (loader === "neoforge" ? "NeoForge" : loader[0].toUpperCase() + loader.slice(1))].filter(Boolean).join(" + ") })}</small>}
            </div>
          )}
          <div ref={sentinelRef} className="scroll-sentinel" />
          {!loading && more && hits.length > 0 && (!("IntersectionObserver" in window) || loadFailed) && (
            <button className="ghost load-more" onClick={loadMore}>
              {t("common.loadMore")}
            </button>
          )}
        </div>
      </section>
    </div>
  );
}
