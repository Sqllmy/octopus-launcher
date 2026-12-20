import { useEffect, useMemo, useState, type CSSProperties, type ReactNode } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { ArrowRight, Clock, FolderOpen, Globe2, HardDrive, Image as ImageIcon, Layers, Map as MapIcon, Newspaper, Pencil, Play, Puzzle, ScrollText, Server, Square } from "lucide-react";
import * as api from "../api";
import type { ChangelogEntry, DashboardExtras, DashboardStats, Instance, NewsEntry, QuickPlay, Screenshot } from "../api";
import { useTranslation } from "../i18n";
import { fmtDate, fmtPlaytime, fmtRelative, fmtSize, LOADER_LABEL, supportsQuickPlay } from "../util";
import CardModal, { type CardDetail } from "./CardModal";
import { useInstanceGroups } from "../useInstanceGroups";
import CustomSelect from "./CustomSelect";
import InstIcon from "./InstIcon";

const nav = (target: string) => window.dispatchEvent(new CustomEvent("octopus:nav", { detail: target }));
/** Krótki, czysty tekst z markdownu: pierwsze `max` niepustych linii bez znaczników. */
function excerpt(md: string, max: number, chars = 120): string[] {
  return md
    .split("\n")
    .map((l) => l.replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1").replace(/^[\s>#*+-]+/, "").replace(/[*_`~]/g, "").trim())
    .filter(Boolean)
    .slice(0, max)
    .map((l) => (l.length > chars ? l.slice(0, chars - 1) + "…" : l));
}

const ROWS = 4;
const loaderOf = (i: Instance) => (i.loader === "vanilla" ? "Vanilla" : LOADER_LABEL[i.loader]);

/** Ekran główny: kontynuacja gry, szybkie dołączanie do serwerów i światów, statystyki i przypięte paczki. */
export default function DashboardView({
  instances,
  playingId,
  running,
  busy,
  onPlay,
  banner,
}: {
  instances: Instance[];
  playingId: string | null;
  running: boolean;
  busy: boolean;
  onPlay: (id: string, quick?: QuickPlay) => void;
  /** Baner na samej górze widoku (np. dostępna aktualizacja launchera). */
  banner?: ReactNode;
}) {
  const { t, lang } = useTranslation();
  const starred = useInstanceGroups().data.starred;
  const recent = useMemo(() => [...instances].sort((a, b) => b.lastPlayed - a.lastPlayed), [instances]);
  const last = recent[0] ?? null;
  const [joinId, setJoinId] = useState<string | null>(null);
  const joinInst = instances.find((i) => i.id === joinId) ?? last;
  const [extras, setExtras] = useState<DashboardExtras | null>(null);
  const [stats, setStats] = useState<DashboardStats | null>(null);
  const [shots, setShots] = useState<Screenshot[] | null>(null);
  const [news, setNews] = useState<NewsEntry[] | null>(null);
  const [changes, setChanges] = useState<ChangelogEntry[] | null>(null);
  const [card, setCard] = useState<CardDetail | null>(null);

  // zrzuty ekranu i wpisy Trello: niezależne od reszty widoku, błąd (np. brak internetu) daje po prostu pusty stan
  useEffect(() => {
    let cancelled = false;
    api.listScreenshots(null).then((l) => !cancelled && setShots([...l].sort((a, b) => b.createdAt - a.createdAt).slice(0, 4))).catch(() => !cancelled && setShots([]));
    api.getRoadmap(false).then((r) => !cancelled && (setNews(r.news.slice(0, 2)), setChanges(r.changelog.slice(0, 2)))).catch(() => !cancelled && (setNews([]), setChanges([])));
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    let cancelled = false;
    api.dashboardStats().then((s) => !cancelled && setStats(s)).catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [instances.length]);

  const joinKey = joinInst?.id ?? "";
  useEffect(() => {
    let cancelled = false;
    setExtras(null);
    if (joinKey) api.dashboardExtras(joinKey).then((e) => !cancelled && setExtras(e)).catch(() => !cancelled && setExtras({ servers: [], worlds: [] }));
    return () => {
      cancelled = true;
    };
  }, [joinKey]);

  const totalPlay = instances.reduce((n, i) => n + i.playtimeSecs, 0);
  const top = [...instances].filter((i) => i.playtimeSecs > 0).sort((a, b) => b.playtimeSecs - a.playtimeSecs).slice(0, 5);
  const pinned = useMemo(() => {
    const pins = instances.filter((i) => starred.includes(i.id));
    const rest = recent.filter((i) => !starred.includes(i.id));
    return [...pins, ...rest].slice(0, 6);
  }, [instances, starred, recent]);

  const playBtn = (i: Instance, quick?: QuickPlay, label?: string, title?: string) => {
    const live = playingId === i.id && running;
    return (
      <button
        className={live ? "ghost sm danger" : "primary sm santa-hat"}
        disabled={!live && busy}
        title={title}
        onClick={(e) => {
          e.stopPropagation();
          onPlay(i.id, live ? undefined : quick);
        }}
      >
        {live ? <><Square size={13} className="ic" />{t("home.stop")}</> : <><Play size={13} className="ic" />{label ?? t("home.play")}</>}
      </button>
    );
  };

  if (instances.length === 0) {
    return (
      <div className="page">
        {banner}
        <div className="section-head"><h1>{t("home.title")}</h1></div>
        <section className="panel pad-lg home-empty">
          <Layers size={28} />
          <b>{t("home.empty")}</b>
          <p className="muted">{t("home.emptyHint")}</p>
          <button className="primary" onClick={() => nav("instances")}>{t("home.openInstances")}</button>
        </section>
      </div>
    );
  }

  const modern = joinInst ? supportsQuickPlay(joinInst.mcVersion) : false;
  return (
    <div className="page home">
      {banner}
      <div className="section-head"><h1>{t("home.title")}</h1></div>

      {last && (
        <section className="panel home-hero" style={{ "--inst": last.color || "var(--accent)" } as CSSProperties}>
          <InstIcon inst={last} size={52} radius={13} />
          <div className="home-hero-text">
            <small className="muted">{t("home.continue")}</small>
            <h2 title={last.name}>{last.name}</h2>
            <div className="home-chips">
              <span className="home-chip">MC {last.mcVersion}</span>
              <span className="home-chip">{loaderOf(last)}</span>
              <span className="home-chip"><Clock size={11} />{last.lastPlayed > 0 ? fmtRelative(String(last.lastPlayed), lang) : t("home.neverPlayed")}</span>
              {last.playtimeSecs > 0 && <span className="home-chip">{fmtPlaytime(last.playtimeSecs)}</span>}
            </div>
          </div>
          <div className="home-hero-actions">
            <button className="ghost sm" title={t("home.edit")} aria-label={t("home.edit")} onClick={() => nav(`instance:${last.id}`)}><Pencil size={14} /></button>
            <button className="ghost sm" title={t("home.openFolder")} aria-label={t("home.openFolder")} onClick={() => api.openInstanceDir(last.id).catch(() => {})}><FolderOpen size={14} /></button>
            {playBtn(last, undefined, t("home.playNow"))}
          </div>
        </section>
      )}

      <section className="home-stats">
        <div className="panel stat"><Clock size={18} /><b>{fmtPlaytime(totalPlay)}</b><small className="muted">{t("home.statPlaytime")}</small></div>
        <div className="panel stat"><Layers size={18} /><b>{instances.length}</b><small className="muted">{t("home.statInstances")}</small></div>
        <div className="panel stat"><Puzzle size={18} /><b>{stats ? stats.mods : "…"}</b><small className="muted">{t("home.statMods")}</small></div>
        <div className="panel stat">
          <HardDrive size={18} />
          <b>{stats ? fmtSize(stats.diskBytes) : "…"}</b>
          <small className="muted">{t("home.statDisk")}{stats?.freeBytes != null ? ` · ${t("home.free", { v: fmtSize(stats.freeBytes) })}` : ""}</small>
        </div>
      </section>

      <div className="home-mid">
        <div className="home-left">
      <section className="panel pad-lg home-join">
        <div className="home-join-head">
          <h3><Play size={15} className="ic" />{t("home.quickJoin")}</h3>
          <div className="home-join-sel">
            {joinInst && <span className={`home-chip ${modern ? "ok" : "warn"}`} title={modern ? t("home.qpModernTip") : t("home.worldNeeds120")}>{modern ? t("home.qpModern") : t("home.qpLegacy")}</span>}
          <CustomSelect value={joinInst?.id ?? ""} onChange={(e) => setJoinId(e.target.value)}>
            {recent.map((i) => <option key={i.id} value={i.id}>{i.name} ({i.mcVersion})</option>)}
          </CustomSelect>
          </div>
        </div>
        <div className="home-join-cols">
          <div className="home-col">
            <b className="home-col-title"><Server size={15} className="ic" />{t("home.servers")}</b>
            {!extras && <span className="muted small">{t("common.loading")}</span>}
            {extras && extras.servers.length === 0 && <span className="home-empty-row">{t("home.noServers")}</span>}
            {extras && extras.servers.length > ROWS && <small className="muted">{t("home.more", { n: extras.servers.length - ROWS })}</small>}
            {joinInst && extras?.servers.slice(0, ROWS).map((s) => (
              <div key={`${s.address}-${s.name}`} className="home-row">
                {s.icon ? <img src={s.icon} alt="" /> : <span className="home-ph"><Globe2 size={18} /></span>}
                <div className="home-row-text"><b title={s.name}>{s.name}</b><small className="muted" title={s.address}>{s.address}</small></div>
                {playBtn(joinInst, { kind: "server", value: s.address }, t("home.join"))}
              </div>
            ))}
          </div>
          <div className="home-col">
            <b className="home-col-title"><MapIcon size={15} className="ic" />{t("home.worlds")}</b>
            {!extras && <span className="muted small">{t("common.loading")}</span>}
            {extras && extras.worlds.length === 0 && <span className="home-empty-row">{t("home.noWorlds")}</span>}
            {extras && extras.worlds.length > ROWS && <small className="muted">{t("home.more", { n: extras.worlds.length - ROWS })}</small>}
            {joinInst && extras?.worlds.slice(0, ROWS).map((w) => (
              <div key={w.folder} className="home-row">
                {w.icon ? <img src={w.icon} alt="" /> : <span className="home-ph"><MapIcon size={18} /></span>}
                <div className="home-row-text">
                  <b title={w.name}>{w.name}</b>
                  <small className="muted">{w.lastPlayed > 0 ? fmtRelative(String(w.lastPlayed), lang) : "—"}</small>
                </div>
                {modern
                  ? playBtn(joinInst, { kind: "world", value: w.folder }, t("home.openWorld"))
                  : playBtn(joinInst, undefined, t("home.launchInstance"), t("home.worldNeeds120"))}
              </div>
            ))}
          </div>
        </div>
      </section>
      <section className="home-recent">
        <h3 className="home-h3">{starred.length > 0 ? t("home.pinned") : t("home.recent")}</h3>
        <div className="home-grid">
          {pinned.map((i) => (
            <article key={i.id} className="panel home-card">
              <div className="home-card-top">
                <InstIcon inst={i} size={40} radius={10} />
                <div className="home-row-text"><b title={i.name}>{i.name}</b><small className="muted">{i.mcVersion} · {loaderOf(i)}</small></div>
              </div>
              <div className="home-card-actions">
                {playBtn(i)}
                <button className="ghost sm" title={t("home.edit")} aria-label={t("home.edit")} onClick={() => nav(`instance:${i.id}`)}><Pencil size={13} /></button>
              </div>
            </article>
          ))}
        </div>
      </section>
      <section className="panel pad-lg home-fill">
        <div className="home-sec-head">
          <h3><ImageIcon size={15} className="ic" />{t("home.screenshots")}</h3>
          <button className="ghost sm" onClick={() => nav("screenshots")}>{t("home.seeAll")}<ArrowRight size={13} className="ic" /></button>
        </div>
        {!shots && <div className="home-shots">{[0, 1, 2, 3].map((i) => <span key={i} className="rm-sk home-shot-sk" />)}</div>}
        {shots && shots.length === 0 && <span className="muted small">{t("home.noShots")}</span>}
        {shots && shots.length > 0 && (
          <div className="home-shots">
            {shots.map((sh) => (
              <button key={sh.id} className="home-shot" title={`${sh.instanceName} · ${fmtDate(sh.createdAt, lang)}`} onClick={() => nav(`media:${sh.instanceId}:screenshots`)}>
                <span className="home-shot-img"><img src={convertFileSrc(sh.filePath)} alt={sh.filename} loading="lazy" decoding="async" draggable={false} /></span>
                <span className="home-shot-cap"><b>{sh.instanceName}</b><small className="muted">{fmtDate(sh.createdAt, lang)}</small></span>
              </button>
            ))}
          </div>
        )}
      </section>
        </div>
        <div className="home-right">
      <section className="panel pad-lg home-top-panel">
        <h3><Clock size={15} className="ic" />{t("home.topInstances")}</h3>
        {top.length === 0 && <span className="muted small">{t("home.noPlaytime")}</span>}
        <div className="home-top">
          {top.map((i, n) => {
            const pct = totalPlay > 0 ? Math.round((i.playtimeSecs / totalPlay) * 100) : 0;
            return (
              <div key={i.id} className="home-top-row">
                <span className="home-rank">{n + 1}</span>
                <div className="home-top-main">
                  <span className="home-top-name" title={i.name}>{i.name}</span>
                  <span className="home-bar"><i style={{ width: `${Math.max(3, pct)}%` }} /></span>
                </div>
                <span className="home-top-time">{fmtPlaytime(i.playtimeSecs)}</span>
                <span className="home-chip">{pct}%</span>
              </div>
            );
          })}
        </div>
      </section>
      <section className="panel pad-lg">
        <div className="home-sec-head">
          <h3><Newspaper size={15} className="ic" />{t("home.news")}</h3>
          <button className="ghost sm" onClick={() => nav("news")}>{t("home.seeAll")}<ArrowRight size={13} className="ic" /></button>
        </div>
        {!news && <span className="rm-sk home-feed-sk" />}
        {news && news.length === 0 && <span className="muted small">{t("home.noNews")}</span>}
        {news?.map((n) => (
          <button key={n.id} className="home-feed" onClick={() => setCard({ title: n.title, status: n.list, labels: n.labels, body: n.body, url: n.url })}>
            <b>{n.title}</b>
            <small className="muted">{fmtRelative(n.updatedAt, lang)}</small>
            <span className="muted">{excerpt(n.body, 2, 140).join(" ")}</span>
          </button>
        ))}
      </section>

      <section className="panel pad-lg home-fill">
        <div className="home-sec-head">
          <h3><ScrollText size={15} className="ic" />{t("home.changelogs")}</h3>
          <button className="ghost sm" onClick={() => nav("changelog")}>{t("home.seeAll")}<ArrowRight size={13} className="ic" /></button>
        </div>
        {!changes && <span className="rm-sk home-feed-sk" />}
        {changes && changes.length === 0 && <span className="muted small">{t("home.noChangelogs")}</span>}
        {changes?.map((c) => (
          <button key={c.id} className="home-feed" onClick={() => setCard({ title: c.version, status: c.list, labels: c.labels, body: c.body, url: c.url })}>
            <b>{c.version}</b>
            <ul>{excerpt(c.body, 3, 90).map((l, i) => <li key={i}>{l}</li>)}</ul>
          </button>
        ))}
      </section>
        </div>
      </div>
      {card && <CardModal card={card} onClose={() => setCard(null)} />}
    </div>
  );
}
