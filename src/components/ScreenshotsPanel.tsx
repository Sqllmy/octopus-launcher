import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { convertFileSrc } from "@tauri-apps/api/core";
import { ChevronLeft, ChevronRight, Copy, FolderOpen, ImageOff, Pencil, Search, Trash2, X } from "lucide-react";
import * as api from "../api";
import type { Screenshot } from "../api";
import { useTranslation } from "../i18n";
import { fmtSize } from "../util";
import Modal from "./Modal";
import { useToast } from "./mediaCommon";

function fmtWhen(unix: number, lang: string) {
  return unix ? new Date(unix * 1000).toLocaleString(lang, { dateStyle: "medium", timeStyle: "short" }) : "—";
}

/** Galeria zrzutów ekranu: jednego profilu (`instanceId`) albo wszystkich (`null`). */
export default function ScreenshotsPanel({ instanceId }: { instanceId: string | null }) {
  const { t, lang } = useTranslation();
  const [items, setItems] = useState<Screenshot[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [oldest, setOldest] = useState(false);
  const [open, setOpen] = useState<number | null>(null);
  const [renaming, setRenaming] = useState<Screenshot | null>(null);
  const [newName, setNewName] = useState("");
  const [confirmId, setConfirmId] = useState<string | null>(null);
  const toast = useToast();

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      setItems(await api.listScreenshots(instanceId));
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, [instanceId]);
  useEffect(() => {
    void load();
  }, [load]);

  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    const f = q ? items.filter((s) => s.filename.toLowerCase().includes(q) || s.instanceName.toLowerCase().includes(q)) : items;
    return oldest ? [...f].reverse() : f;
  }, [items, query, oldest]);

  const fail = (e: unknown) => toast.show(String(e), true);
  const copy = (s: Screenshot) => api.copyScreenshot(s.filePath).then(() => toast.show(t("shots.copied"))).catch(fail);
  const reveal = (s: Screenshot) => api.revealInFileManager(s.filePath).catch(fail);
  const remove = async (s: Screenshot) => {
    if (confirmId !== s.id) return setConfirmId(s.id);
    setConfirmId(null);
    try {
      await api.deleteScreenshot(s.filePath);
      setItems((l) => l.filter((x) => x.id !== s.id));
      setOpen(null);
      toast.show(t("shots.deleted"));
    } catch (e) {
      fail(e);
    }
  };
  const startRename = (s: Screenshot) => {
    setRenaming(s);
    setNewName(s.filename.replace(/\.[^.]+$/, ""));
  };
  const doRename = async () => {
    if (!renaming) return;
    try {
      await api.renameScreenshot(renaming.filePath, newName);
      setRenaming(null);
      await load();
      toast.show(t("shots.renamed"));
    } catch (e) {
      fail(e);
    }
  };

  // klawiatura w lightboxie
  useEffect(() => {
    if (open === null || renaming) return;
    const h = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(null);
      else if (e.key === "ArrowRight") setOpen((i) => (i === null ? i : (i + 1) % shown.length));
      else if (e.key === "ArrowLeft") setOpen((i) => (i === null ? i : (i - 1 + shown.length) % shown.length));
    };
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
  }, [open, renaming, shown.length]);
  useEffect(() => setConfirmId(null), [open]);

  const cur = open !== null ? shown[open] : null;
  const actions = (s: Screenshot): { key: string; label: string; icon: ReactNode; run: () => void; danger?: boolean }[] => [
    { key: "copy", label: t("shots.copy"), icon: <Copy size={15} />, run: () => void copy(s) },
    { key: "reveal", label: t("shots.reveal"), icon: <FolderOpen size={15} />, run: () => void reveal(s) },
    { key: "rename", label: t("shots.rename"), icon: <Pencil size={15} />, run: () => startRename(s) },
    { key: "delete", label: confirmId === s.id ? t("shots.confirmDelete") : t("shots.delete"), icon: <Trash2 size={15} />, run: () => void remove(s), danger: true },
  ];

  return (
    <div className="media-panel">
      <div className="media-toolbar">
        <label className="media-search">
          <Search size={15} />
          <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder={t("shots.search")} spellCheck={false} />
        </label>
        <div className="seg">
          <button className={!oldest ? "on" : ""} onClick={() => setOldest(false)}>{t("shots.sortNewest")}</button>
          <button className={oldest ? "on" : ""} onClick={() => setOldest(true)}>{t("shots.sortOldest")}</button>
        </div>
        <span className="muted small media-count">{t("shots.count", { n: shown.length })}</span>
      </div>

      {error && <div className="err">{error}</div>}
      {loading && items.length === 0 && <div className="muted"><span className="spinner sm" /> {t("common.loading")}</div>}
      {!loading && !error && items.length === 0 && (
        <div className="media-empty"><ImageOff size={28} /><span>{t("shots.empty")}</span></div>
      )}
      {items.length > 0 && shown.length === 0 && <div className="media-empty"><span>{t("shots.noMatch")}</span></div>}

      <div className="shot-grid">
        {shown.map((s, i) => (
          <figure key={s.id} className="shot-card">
            <div className="shot-media">
              <button className="shot-thumb" onClick={() => setOpen(i)} aria-label={s.filename}>
                <img src={convertFileSrc(s.filePath)} alt="" loading="lazy" decoding="async" draggable={false} />
              </button>
              <div className="shot-actions">
                {actions(s).map((a) => (
                  <button key={a.key} className={a.danger ? "danger" : ""} title={a.label} aria-label={a.label} onClick={a.run}>
                    {a.icon}
                    {a.danger && confirmId === s.id && <span>{a.label}</span>}
                  </button>
                ))}
              </div>
            </div>
            <figcaption>
              <b title={s.filename}>{s.filename}</b>
              <span className="shot-meta">
                {!instanceId && <span className="tag sm">{s.instanceName}</span>}
                <span>{fmtWhen(s.createdAt, lang)}</span>
              </span>
            </figcaption>
          </figure>
        ))}
      </div>

      {cur &&
        createPortal(
          <div className="lightbox shot-lightbox" onMouseDown={(e) => e.target === e.currentTarget && setOpen(null)}>
            <button className="lb-nav prev" onClick={() => setOpen((open! - 1 + shown.length) % shown.length)} aria-label="‹"><ChevronLeft size={22} /></button>
            <figure>
              <img src={convertFileSrc(cur.filePath)} alt={cur.filename} />
              <figcaption className="shot-info">
                <b>{cur.filename}</b>
                <span className="muted">
                  {cur.instanceName} · {cur.width > 0 ? `${t("shots.dimensions", { w: cur.width, h: cur.height })} · ` : ""}{fmtSize(cur.sizeBytes)} · {fmtWhen(cur.createdAt, lang)}
                </span>
                <span className="shot-lb-actions">
                  {actions(cur).map((a) => (
                    <button key={a.key} className={`ghost sm ${a.danger ? "danger" : ""}`} onClick={a.run}>{a.icon}{a.label}</button>
                  ))}
                </span>
              </figcaption>
            </figure>
            <button className="lb-nav next" onClick={() => setOpen((open! + 1) % shown.length)} aria-label={t("common.next")}><ChevronRight size={22} /></button>
            <button className="x lb-close" onClick={() => setOpen(null)} aria-label={t("common.close")}><X size={20} /></button>
          </div>,
          document.body,
        )}

      {renaming && (
        <Modal title={t("shots.renameTitle")} onClose={() => setRenaming(null)}>
          <label className="field">
            <span>{t("shots.name")}</span>
            <input autoFocus value={newName} spellCheck={false} onChange={(e) => setNewName(e.target.value)} onKeyDown={(e) => e.key === "Enter" && newName.trim() && void doRename()} />
          </label>
          <div className="actions">
            <button className="ghost" onClick={() => setRenaming(null)}>{t("common.cancel")}</button>
            <button className="primary" disabled={!newName.trim()} onClick={() => void doRename()}>{t("common.save")}</button>
          </div>
        </Modal>
      )}
      {toast.node}
    </div>
  );
}
