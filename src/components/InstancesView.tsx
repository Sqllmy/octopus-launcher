import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Clock, FolderOpen, RefreshCw, Star, MoreHorizontal, Play, Puzzle, Settings, Square, Trash2 } from "lucide-react";
import * as api from "../api";
import logo from "../assets/Octopus_logo.png";
import type { Instance } from "../api";
import { useTranslation } from "../i18n";
import { fmtDate, fmtPlaytime, LOADER_LABEL } from "../util";
import FavoritesModal from "./FavoritesModal";
import InstIcon from "./InstIcon";
import ModUpdatesModal from "./ModUpdatesModal";
import type { Phase } from "./TopBar";

function PlayButton({ phase, active, disabled, onClick }: { phase: Phase; active: boolean; disabled: boolean; onClick: () => void }) {
  const { t } = useTranslation();
  const state = active ? phase : "idle";
  return (
    <button
      className={`card-play ${state}`}
      disabled={disabled}
      onClick={(e) => {
        e.stopPropagation();
        onClick();
      }}
    >
      {state === "installing" && <span className="spinner sm" />}
      {state === "idle" && <><Play size={14} fill="currentColor" className="ic" />{t("play.play")}</>}
      {state === "installing" && t("play.preparingShort")}
      {state === "running" && <><Square size={13} fill="currentColor" className="ic" />{t("play.stop")}</>}
    </button>
  );
}

function CardMenu({ inst, busy, onOpen, onDelete }: { inst: Instance; busy: boolean; onOpen: () => void; onDelete: () => void }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  const btnRef = useRef<HTMLButtonElement>(null);
  const popRef = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{ left: number; top: number } | null>(null);

  const close = () => {
    setOpen(false);
    setConfirm(false);
  };

  // Pozycja względem przycisku `...`, z korektą, by menu nie wychodziło poza okno.
  const place = () => {
    const b = btnRef.current?.getBoundingClientRect();
    const p = popRef.current?.getBoundingClientRect();
    if (!b || !p) return;
    const m = 8;
    let left = b.right - p.width;
    let top = b.bottom + 6;
    if (top + p.height > window.innerHeight - m) top = Math.max(m, b.top - p.height - 6);
    left = Math.min(Math.max(m, left), window.innerWidth - p.width - m);
    setPos({ left, top });
  };

  useLayoutEffect(() => {
    if (open) place();
    else setPos(null);
  }, [open, confirm]);

  useEffect(() => {
    if (!open) return;
    const down = (e: MouseEvent) => {
      const n = e.target as Node;
      if (!popRef.current?.contains(n) && !btnRef.current?.contains(n)) close();
    };
    const key = (e: KeyboardEvent) => e.key === "Escape" && close();
    document.addEventListener("mousedown", down);
    document.addEventListener("keydown", key);
    window.addEventListener("resize", place);
    window.addEventListener("scroll", close, true);
    return () => {
      document.removeEventListener("mousedown", down);
      document.removeEventListener("keydown", key);
      window.removeEventListener("resize", place);
      window.removeEventListener("scroll", close, true);
    };
  }, [open]);

  return (
    <div className="card-menu" ref={ref} onClick={(e) => e.stopPropagation()}>
      <button ref={btnRef} className="menu-btn" onClick={() => setOpen((o) => !o)} aria-label={t("inst.menu")} title={t("inst.menu")}>
        <MoreHorizontal size={18} />
      </button>
      {open &&
        createPortal(
        <div
          ref={popRef}
          className="menu-pop"
          style={{ left: pos?.left ?? 0, top: pos?.top ?? 0, visibility: pos ? "visible" : "hidden" }}
          onClick={(e) => e.stopPropagation()}
        >
          <button onClick={() => { setOpen(false); api.openInstanceDir(inst.id).catch(() => {}); }}><FolderOpen size={15} className="ic" />{t("detail.openFolder")}</button>
          <button onClick={() => { setOpen(false); onOpen(); }}><Settings size={15} className="ic" />{t("inst.settings")}</button>
          <button
            className="danger"
            disabled={busy}
            onClick={() => {
              if (!confirm) return setConfirm(true);
              setOpen(false);
              onDelete();
            }}
          >
            <Trash2 size={15} className="ic" />{confirm ? t("detail.confirmDelete") : t("detail.delete")}
          </button>
        </div>,
        document.body,
      )}
    </div>
  );
}

export default function InstancesView({
  instances,
  playingId,
  phase,
  accountOk,
  onOpen,
  onNew,
  onRefresh,
  updCounts,
  onUpdCount,
  onPlay,
  onDelete,
}: {
  instances: Instance[];
  playingId: string | null;
  phase: Phase;
  accountOk: boolean;
  onOpen: (id: string) => void;
  onNew: () => void;
  onRefresh: () => void;
  updCounts: Record<string, number>;
  onUpdCount: (id: string, n: number) => void;
  onPlay: (id: string) => void;
  onDelete: (id: string) => void;
}) {
  const { t, lang } = useTranslation();
  const [favs, setFavs] = useState(false);
  const [upd, setUpd] = useState(false);
  return (
    <div className="page">
      <div className="section-head">
        <div>
          <h1>{t("inst.title")}</h1>
          <span className="muted">{t("inst.count", { n: instances.length })}</span>
        </div>
        <div className="btn-row">
          <button className="ghost" onClick={() => setFavs(true)}>
            <Star size={15} className="ic" />{t("fav.title")}
          </button>
          <button className="ghost" disabled={instances.length === 0} onClick={() => setUpd(true)}>
            <RefreshCw size={15} className="ic" />{t("upd.globalButton")}
          </button>
        </div>
      </div>
      {favs && <FavoritesModal inst={null} instances={instances} onCreatedInstance={onRefresh} onApplied={onRefresh} onClose={() => { setFavs(false); onRefresh(); }} />}
      {upd && <ModUpdatesModal instances={instances} initialIds={instances.map((i) => i.id)} onChanged={onRefresh} onCounts={onUpdCount} onClose={() => setUpd(false)} />}

      {instances.length === 0 ? (
        <div className="empty welcome panel">
          <div className="welcome-glow" />
          <div className="empty-icon"><img src={logo} alt="" draggable={false} /></div>
          <h2>{t("inst.emptyTitle")}</h2>
          <p className="muted">{t("inst.emptyText")}</p>
          <button className="primary" onClick={onNew}>
            + {t("inst.createFirst")}
          </button>
        </div>
      ) : (
        <div className="inst-grid">
          {instances.map((i, n) => {
            const active = playingId === i.id;
            const c = i.color || "#e12525";
            return (
              <div key={i.id} className="stagger-item" style={{ ["--n" as string]: n }}>
                <article className="inst-card panel" style={{ ["--c" as string]: c }} onClick={() => onOpen(i.id)}>
                  <div className="card-hero">
                    <div className={`hero-blur ${i.iconData ? "" : "gen"}`} style={i.iconData ? { backgroundImage: `url(${i.iconData})` } : undefined} />
                    <div className="hero-tint" />
                    <div className="card-status">
                      {active && phase === "running" && <span className="st run"><Play size={11} fill="currentColor" />{t("inst.running")}</span>}
                      {active && phase === "installing" && <span className="st"><span className="spinner sm" />{t("play.preparingShort")}</span>}
                      {!!updCounts[i.id] && <span className="st upd"><RefreshCw size={11} />{t("inst.updates", { n: updCounts[i.id] })}</span>}
                    </div>
                    <InstIcon inst={i} size={84} radius={20} />
                    <span className="loader-tag">
                      {i.loader === "vanilla" ? "Vanilla" : LOADER_LABEL[i.loader]} {i.mcVersion}
                    </span>
                    <CardMenu inst={i} busy={phase !== "idle"} onOpen={() => onOpen(i.id)} onDelete={() => onDelete(i.id)} />
                  </div>
                  <div className="card-body">
                    <h3 title={i.name}>{i.name}</h3>
                    <div className="card-tags">
                      <span className="tag">Minecraft {i.mcVersion}</span>
                      <span className="tag">{i.loader === "vanilla" ? "Vanilla" : `${LOADER_LABEL[i.loader]}${i.loaderVersion ? ` ${i.loaderVersion}` : ""}`}</span>
                    </div>
                    <div className="card-stats">
                      <span title={t("inst.mods")}><Puzzle size={14} className="ic" />{t("inst.modsN", { n: i.modsCount ?? 0 })}</span>
                      <span title={t("inst.playtime")}><Clock size={14} className="ic" />{fmtPlaytime(i.playtimeSecs)}</span>
                      <span title={t("detail.lastPlayed")}><Play size={13} className="ic" />{i.lastPlayed ? fmtDate(i.lastPlayed, lang) : t("inst.never")}</span>
                    </div>
                    <PlayButton
                      phase={phase}
                      active={active}
                      disabled={!accountOk || (phase !== "idle" && !active) || (phase === "installing" && active)}
                      onClick={() => onPlay(i.id)}
                    />
                  </div>
                </article>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
