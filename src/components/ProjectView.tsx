import { useCallback, useEffect, useMemo, useState } from "react";
import { AlertTriangle, ArrowLeft, Heart, Scale, ArrowUpRight, CheckCircle2, ChevronRight, Clock, Download, Package, Puzzle, RefreshCw, Server, User, X } from "lucide-react";
import * as api from "../api";
import type { Changelog, ContentKind, Instance, Loader, ModHit, ProjectDetail, ProjectVersion } from "../api";
import { useTranslation } from "../i18n";
import { fmtCount, fmtIso, fmtSize, LOADER_LABEL } from "../util";
import { useQueue } from "../queue";
import RichText from "./RichText";
import CustomSelect from "./CustomSelect";

type PTab = "overview" | "gallery" | "versions";
type InstState = { phase: "queued" } | { phase: "busy" } | { phase: "done"; text: string } | { phase: "error"; text: string };

const NEW_INSTANCE = "__new__";
const SUPPORTED_LOADERS: Loader[] = ["fabric", "forge", "neoforge"];

function mcKey(v: string): number[] {
  return v.split(/[^0-9]+/).filter(Boolean).map(Number);
}
function cmpMc(a: string, b: string): number {
  const [x, y] = [mcKey(a), mcKey(b)];
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    const d = (y[i] ?? 0) - (x[i] ?? 0);
    if (d) return d;
  }
  return 0;
}

function Spinner() {
  return <span className="spinner sm" />;
}

function Lightbox({ items, index, onIndex, onClose }: { items: ProjectDetail["gallery"]; index: number; onIndex: (i: number) => void; onClose: () => void }) {
  const { t } = useTranslation();
  useEffect(() => {
    const h = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
      if (e.key === "ArrowRight") onIndex((index + 1) % items.length);
      if (e.key === "ArrowLeft") onIndex((index - 1 + items.length) % items.length);
    };
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
  }, [index, items.length, onIndex, onClose]);
  const it = items[index];
  return (
    <div className="lightbox" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <button className="lb-nav prev" onClick={() => onIndex((index - 1 + items.length) % items.length)} aria-label="‹">
        ‹
      </button>
      <figure>
        <img src={it.url} alt={it.title ?? ""} />
        {(it.title || it.description) && (
          <figcaption>
            {it.title && <b>{it.title}</b>}
            {it.description && <span className="muted"> {it.description}</span>}
          </figcaption>
        )}
      </figure>
      <button className="lb-nav next" onClick={() => onIndex((index + 1) % items.length)} aria-label={t("common.next")}>
        <ChevronRight size={22} />
      </button>
      <button className="x lb-close" onClick={onClose} aria-label={t("common.close")}>
        <X size={20} />
      </button>
    </div>
  );
}

function VersionRow({
  v,
  kind,
  source,
  projectId,
  warn,
  state,
  onInstall,
}: {
  v: ProjectVersion;
  kind: ContentKind;
  source: ProjectDetail["source"];
  projectId: string;
  warn: boolean;
  state: InstState | undefined;
  onInstall: () => void;
}) {
  const { t, lang } = useTranslation();
  const [open, setOpen] = useState(false);
  const [log, setLog] = useState<Changelog | null>(null);
  const [loading, setLoading] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const queue = useQueue();
  const [sp, setSp] = useState<{ phase: "idle" | "queued" | "busy" | "done" | "error"; text?: string; path?: string }>({ phase: "idle" });
  const getServerPack = () => {
    setSp({ phase: "queued" });
    queue
      .enqueue({
        title: `${t("project.serverPack")}: ${v.name || v.versionNumber}`,
        onStart: () => setSp({ phase: "busy" }),
        run: () => api.downloadServerPack(source, projectId, v.id),
      })
      .then((r) => setSp({ phase: "done", text: `${r.filename} · ${fmtSize(r.size)}`, path: r.path }))
      .catch((e) => setSp({ phase: "error", text: String(e) }));
  };

  const toggle = async () => {
    setOpen((o) => !o);
    if (log || loading) return;
    setLoading(true);
    try {
      setLog(await api.getChangelog(source, projectId, v.id));
    } catch (e) {
      setErr(String(e));
    } finally {
      setLoading(false);
    }
  };

  const type = ["release", "beta", "alpha"].includes(v.versionType) ? v.versionType : "release";
  const shownGv = v.gameVersions.slice(0, 4);
  return (
    <div className="ver-row panel">
      <div className="ver-main">
        <span className={`vtype ${type}`}>{t(`project.type.${type}`)}</span>
        <div className="ver-title">
          <b title={v.name}>{v.name || v.versionNumber}</b>
          <small className="muted">
            {v.versionNumber !== v.name && v.versionNumber ? `${v.versionNumber} · ` : ""}
            {fmtIso(v.datePublished, lang)}
            {v.downloads > 0 ? ` · ${fmtCount(v.downloads)} ${t("project.downloadsShort")}` : ""}
            {v.size ? ` · ${fmtSize(v.size)}` : ""}
          </small>
        </div>
        <div className="ver-tags">
          {shownGv.map((g) => (
            <span key={g} className="tag sm">
              {g}
            </span>
          ))}
          {v.gameVersions.length > shownGv.length && <span className="tag sm">+{v.gameVersions.length - shownGv.length}</span>}
          {kind !== "shader" && kind !== "resourcepack" &&
            v.loaders.map((l) => (
              <span key={l} className="tag sm alt">
                {LOADER_LABEL[l as Loader] ?? l}
              </span>
            ))}
        </div>
        {v.serverPack && (
          <button className="ghost sm" disabled={sp.phase === "queued" || sp.phase === "busy"} onClick={getServerPack} title={v.serverPack.filename ?? t("project.serverPackHint")}>
            {sp.phase === "busy" ? <Spinner /> : sp.phase === "queued" ? <Clock size={14} className="ic" /> : <Server size={14} className="ic" />}
            {t("project.serverPack")}
          </button>
        )}
        <button className="ghost sm" onClick={toggle}>
          {open ? t("project.hideChangelog") : t("project.changelog")}
        </button>
        <button
          className={`primary sm ${state?.phase === "done" ? "done" : ""}`}
          disabled={state?.phase === "busy" || state?.phase === "queued" || state?.phase === "done"}
          onClick={onInstall}
          title={warn ? t("project.incompatible") : ""}
        >
          {state?.phase === "busy" ? <Spinner /> : state?.phase === "queued" ? <><Clock size={14} className="ic" />{t("queue.queued")}</> : state?.phase === "done" ? <><CheckCircle2 size={14} className="ic" />{state.text}</> : kind === "modpack" ? t("project.createInstance") : t("project.install")}
        </button>
      </div>
      {warn && <small className="warn-text"><AlertTriangle size={13} className="ic" />{t("project.incompatible")}</small>}
      {state?.phase === "error" && <small className="bad-text">{state.text}</small>}
      {sp.phase === "done" && sp.path && (
        <small className="muted">
          <CheckCircle2 size={13} className="ic" />{t("project.serverPackDone", { name: sp.text ?? "" })}{" "}
          <button className="link-btn" onClick={() => api.revealInFileManager(sp.path!).catch(() => {})}>{t("octo.reveal")}</button>
        </small>
      )}
      {sp.phase === "error" && <small className="bad-text">{sp.text}</small>}
      {open && (
        <div className="ver-log">
          {loading && <span className="muted small"><Spinner /> {t("common.loading")}</span>}
          {err && <span className="bad-text">{err}</span>}
          {log && (log.text.trim() ? <RichText text={log.text} format={log.format} /> : <span className="muted small">{t("project.noChangelog")}</span>)}
        </div>
      )}
    </div>
  );
}

export default function ProjectView({
  hit,
  kind,
  instances,
  instanceId,
  onInstance,
  onBack,
  onInstalled,
  onModpack,
}: {
  hit: ModHit;
  kind: ContentKind;
  instances: Instance[];
  instanceId: string | null;
  onInstance: (id: string) => void;
  onBack: () => void;
  onInstalled: () => void;
  onModpack: (i: Instance) => void;
}) {
  const { t, lang } = useTranslation();
  const queue = useQueue();
  const isPack = kind === "modpack";
  const [detail, setDetail] = useState<ProjectDetail | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [tab, setTab] = useState<PTab>("overview");
  const [lb, setLb] = useState<number | null>(null);

  const inst = instances.find((i) => i.id === instanceId) ?? null;
  const [target, setTarget] = useState<string>(isPack ? "" : (instanceId ?? NEW_INSTANCE));
  const targetInst = instances.find((i) => i.id === target) ?? null;

  const [mc, setMc] = useState("");
  const [loader, setLoader] = useState("");
  const [versions, setVersions] = useState<ProjectVersion[]>([]);
  const [vLoading, setVLoading] = useState(false);
  const [vError, setVError] = useState<string | null>(null);
  const [vMore, setVMore] = useState(false);
  const [channel, setChannel] = useState<"" | "release" | "beta" | "alpha">("");
  const [vQuery, setVQuery] = useState("");
  const [states, setStates] = useState<Record<string, InstState>>({});
  const [filtersReady, setFiltersReady] = useState(false);

  useEffect(() => {
    let cancelled = false;
    setDetail(null);
    setError(null);
    api
      .getProject(hit.source, kind, hit.projectId)
      .then((d) => {
        if (cancelled) return;
        setDetail(d);
        // domyślne filtry wersji wg wybranego profilu
        if (!isPack && inst) {
          if (d.gameVersions.includes(inst.mcVersion)) setMc(inst.mcVersion);
          if (kind === "mod" && d.loaders.includes(inst.loader)) setLoader(inst.loader);
        }
        setFiltersReady(true);
      })
      .catch((e) => !cancelled && setError(String(e)));
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [hit.source, hit.projectId, kind]);

  const loadVersions = useCallback(
    async (offset: number) => {
      setVLoading(true);
      setVError(null);
      try {
        const list = await api.getProjectVersions(hit.source, kind, hit.projectId, mc, loader, offset);
        setVersions((cur) => (offset === 0 ? list : [...cur, ...list]));
        setVMore(list.length >= 50);
      } catch (e) {
        if (offset === 0) setVersions([]);
        setVError(String(e));
      } finally {
        setVLoading(false);
      }
    },
    [hit.source, hit.projectId, kind, mc, loader],
  );

  useEffect(() => {
    if (tab === "versions" && filtersReady) loadVersions(0);
  }, [tab, filtersReady, loadVersions]);

  const mcOptions = useMemo(() => [...(detail?.gameVersions ?? [])].sort(cmpMc), [detail]);
  const loaderOptions = detail?.loaders.filter((l) => l !== "quilt") ?? [];

  const shownVersions = useMemo(() => {
    const q = vQuery.trim().toLowerCase();
    return versions.filter((v) => {
      if (channel && v.versionType !== channel) return false;
      return !q || `${v.name} ${v.versionNumber} ${v.gameVersions.join(" ")}`.toLowerCase().includes(q);
    });
  }, [versions, channel, vQuery]);

  const compat = (v: ProjectVersion): boolean => {
    if (isPack || !targetInst) return true;
    const mcOk = v.gameVersions.length === 0 || v.gameVersions.includes(targetInst.mcVersion);
    const ldOk = kind !== "mod" || v.loaders.length === 0 || v.loaders.includes(targetInst.loader);
    return mcOk && ldOk;
  };

  const setState = (id: string, s: InstState) => setStates((m) => ({ ...m, [id]: s }));

  const install = (v: ProjectVersion) => {
    if (!detail) return;
    setState(v.id, { phase: "queued" });
    void queue.enqueue({
      title: `${detail.title} ${v.name ?? ""}`.trim(),
      onStart: () => setState(v.id, { phase: "busy" }),
      run: () => doInstall(v),
    });
  };

  const doInstall = async (v: ProjectVersion) => {
    if (!detail) return;
    try {
      if (isPack) {
        const created = await api.installModpack(hit.source, hit.projectId, v.id, detail.iconUrl ?? hit.iconUrl);
        onModpack(created);
        setState(v.id, { phase: "done", text: t("project.instanceCreated") });
        return;
      }
      let dest = targetInst;
      if (!dest) {
        const mcv = v.gameVersions.filter((g) => /^\d+\.\d+(\.\d+)?$/.test(g)).sort(cmpMc)[0] ?? v.gameVersions[0];
        if (!mcv) throw new Error(t("project.noGameVersion"));
        let ld: Loader = "vanilla";
        if (kind === "mod") {
          const l = v.loaders.find((x) => SUPPORTED_LOADERS.includes(x as Loader)) as Loader | undefined;
          if (!l) throw new Error(t("project.noLoader"));
          ld = l;
        }
        dest = await api.createInstance({
          name: detail.title.slice(0, 40),
          mcVersion: mc && v.gameVersions.includes(mc) ? mc : mcv,
          loader: ld,
          color: "#3b82f6",
          icon: "pickaxe",
        });
        onModpack(dest); // odśwież listę profili i zaznacz nowy
        setTarget(dest.id);
      }
      const r = await api.installContent(hit.source, kind, dest.id, hit.projectId, v.id);
      const deps = r.installed.length - 1;
      setState(v.id, { phase: "done", text: deps > 0 ? t("project.installedDeps", { n: deps }) : t("project.installed") });
      onInstalled();
    } catch (e) {
      setState(v.id, { phase: "error", text: String(e) });
    }
  };

  const open = () => detail && api.openUrl(detail.externalUrl).catch(() => {});

  const icon = detail?.iconUrl ?? hit.iconUrl;
  return (
    <div className="project">
      <div className="proj-head panel">
        <button className="ghost sm back-btn" onClick={onBack}>
          <ArrowLeft size={14} className="ic" />{t("project.back")}
        </button>
        {icon ? <img className="proj-icon" src={icon} alt="" /> : <div className="proj-icon ph">{isPack ? <Package size={32} /> : <Puzzle size={32} />}</div>}
        <div className="proj-title">
          <h1>{detail?.title ?? hit.title}</h1>
          <p className="muted">{detail?.summary ?? hit.description}</p>
          <div className="proj-meta">
            <span><User size={14} className="ic" />{detail?.author || hit.author}</span>
            <span><Download size={14} className="ic" />{fmtCount(detail?.downloads ?? hit.downloads)}</span>
            {detail && <span><RefreshCw size={14} className="ic" />{t("project.updated")} {fmtIso(detail.updated, lang)}</span>}
            {detail?.followers != null && <span><Heart size={14} className="ic" />{fmtCount(detail.followers)} {t("project.followers")}</span>}
            {detail?.license && <span><Scale size={14} className="ic" />{detail.license}</span>}
            <span className="tag sm src">{t(`source.${hit.source}`)}</span>
          </div>
          {detail && detail.categories.length > 0 && (
            <div className="tags">
              {detail.categories.slice(0, 10).map((c) => (
                <span key={c} className="tag sm">
                  {c}
                </span>
              ))}
            </div>
          )}
        </div>
        <button className="ghost" onClick={open} disabled={!detail}>
          {t("project.openInBrowser")}<ArrowUpRight size={14} className="ic r" />
        </button>
      </div>

      <nav className="tabs panel">
        {(["overview", "gallery", "versions"] as PTab[]).map((x) => (
          <button key={x} className={tab === x ? "on" : ""} onClick={() => setTab(x)}>
            {t(`project.tab.${x}`)}
            {x === "gallery" && detail && detail.gallery.length > 0 ? ` (${detail.gallery.length})` : ""}
          </button>
        ))}
      </nav>

      <div className="proj-body" key={tab}>
        {error && <div className="notice panel err">{error}</div>}
        {!detail && !error && (
          <div className="muted pad">
            <Spinner /> {t("common.loading")}
          </div>
        )}

        {detail && tab === "overview" && (
          <div className="overview-grid">
            <section className="panel pad-lg rich-wrap">
              {detail.gallery.length > 0 && (
                <div className="gallery-strip">
                  {detail.gallery.slice(0, 4).map((g, i) => (
                    <button key={g.url} className="shot" onClick={() => setLb(i)} title={g.title ?? ""}>
                      <img src={g.url} alt={g.title ?? ""} loading="lazy" />
                    </button>
                  ))}
                  {detail.gallery.length > 4 && <button className="ghost sm" onClick={() => setTab("gallery")}>{t("project.allScreenshots", { n: detail.gallery.length })}</button>}
                </div>
              )}
              {detail.body.trim() ? <RichText text={detail.body} format={detail.bodyFormat} /> : <span className="muted">{t("project.noDescription")}</span>}
            </section>
            <aside className="panel pad-lg side-facts">
              <dl className="facts">
                <dt>{t("project.downloads")}</dt>
                <dd>{detail.downloads.toLocaleString(lang)}</dd>
                {detail.followers != null && (
                  <>
                    <dt>{t("project.followers")}</dt>
                    <dd>{detail.followers.toLocaleString(lang)}</dd>
                  </>
                )}
                <dt>{t("project.published")}</dt>
                <dd>{fmtIso(detail.published, lang)}</dd>
                <dt>{t("project.updated")}</dt>
                <dd>{fmtIso(detail.updated, lang)}</dd>
                {detail.license && (
                  <>
                    <dt>{t("project.license")}</dt>
                    <dd>{detail.license}</dd>
                  </>
                )}
                {detail.loaders.length > 0 && (
                  <>
                    <dt>{t("project.loaders")}</dt>
                    <dd>{detail.loaders.map((l) => LOADER_LABEL[l as Loader] ?? l).join(", ")}</dd>
                  </>
                )}
                {detail.gameVersions.length > 0 && (
                  <>
                    <dt>Minecraft</dt>
                    <dd>
                      {mcOptions.slice(0, 6).join(", ")}
                      {mcOptions.length > 6 ? ` +${mcOptions.length - 6}` : ""}
                    </dd>
                  </>
                )}
              </dl>
              {detail.links.length > 0 && (
                <div className="link-list">
                  {detail.links.map((l) => (
                    <button key={l.url} className="link" onClick={() => api.openUrl(l.url).catch(() => {})}>
                      {l.name}<ArrowUpRight size={14} className="ic r" />
                    </button>
                  ))}
                </div>
              )}
            </aside>
          </div>
        )}

        {detail && tab === "gallery" &&
          (detail.gallery.length === 0 ? (
            <div className="muted pad">{t("project.noGallery")}</div>
          ) : (
            <div className="gallery">
              {detail.gallery.map((g, i) => (
                <button key={g.url} className="shot panel" onClick={() => setLb(i)} title={g.title ?? ""}>
                  <img src={g.url} alt={g.title ?? ""} loading="lazy" />
                  {g.title && <span>{g.title}</span>}
                </button>
              ))}
            </div>
          ))}

        {detail && tab === "versions" && (
          <div className="versions-tab">
            <div className="ver-filters panel">
              {!isPack && (
                <label className="field">
                  <span>{t("project.targetInstance")}</span>
                  <CustomSelect
                    value={target}
                    onChange={(e) => {
                      setTarget(e.target.value);
                      if (e.target.value !== NEW_INSTANCE) onInstance(e.target.value);
                    }}
                  >
                    <option value={NEW_INSTANCE}>+ {t("project.newInstance")}</option>
                    {instances.map((i) => (
                      <option key={i.id} value={i.id}>
                        {i.icon} {i.name} ({i.mcVersion}
                        {i.loader !== "vanilla" ? `, ${LOADER_LABEL[i.loader]}` : ""})
                      </option>
                    ))}
                  </CustomSelect>
                </label>
              )}
              <label className="field">
                <span>{t("project.mcVersion")}</span>
                <CustomSelect value={mc} onChange={(e) => setMc(e.target.value)}>
                  <option value="">{t("project.allVersions")}</option>
                  {mcOptions.map((g) => (
                    <option key={g} value={g}>
                      {g}
                    </option>
                  ))}
                </CustomSelect>
              </label>
              {kind !== "shader" && kind !== "resourcepack" && loaderOptions.length > 0 && (
                <label className="field">
                  <span>{t("project.loader")}</span>
                  <CustomSelect value={loader} onChange={(e) => setLoader(e.target.value)}>
                    <option value="">{t("project.allLoaders")}</option>
                    {loaderOptions.map((l) => (
                      <option key={l} value={l}>
                        {LOADER_LABEL[l as Loader] ?? l}
                      </option>
                    ))}
                  </CustomSelect>
                </label>
              )}
            </div>

            <div className="ver-channels panel">
              {(["", "release", "beta", "alpha"] as const).map((c) => (
                <button key={c || "all"} className={`chip ${channel === c ? "on" : ""}`} onClick={() => setChannel(c)}>
                  {c ? t(`project.type.${c}`) : t("project.allChannels")}
                </button>
              ))}
              <input className="ver-search" value={vQuery} onChange={(e) => setVQuery(e.target.value)} placeholder={t("project.versionSearch")} />
            </div>
            {vError && <div className="notice panel err">{vError}</div>}
            <div className="ver-list">
              {shownVersions.map((v) => (
                <VersionRow
                  key={v.id}
                  v={v}
                  kind={kind}
                  source={hit.source}
                  projectId={hit.projectId}
                  warn={!compat(v)}
                  state={states[v.id]}
                  onInstall={() => install(v)}
                />
              ))}
            </div>
            {vLoading && (
              <div className="muted pad">
                <Spinner /> {t("common.loading")}
              </div>
            )}
            {!vLoading && !vError && versions.length > 0 && shownVersions.length === 0 && <div className="muted pad">{t("project.noVersionsMatch")}</div>}
            {!vLoading && !vError && versions.length === 0 && <div className="muted pad">{t("project.noVersions")}</div>}
            {!vLoading && vMore && (
              <button className="ghost load-more" onClick={() => loadVersions(versions.length)}>
                {t("common.loadMore")}
              </button>
            )}
          </div>
        )}
      </div>

      {detail && lb !== null && <Lightbox items={detail.gallery} index={lb} onIndex={setLb} onClose={() => setLb(null)} />}
    </div>
  );
}
