import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { AlertTriangle, Bell, CheckCircle2, Download, Info, Trash2, X } from "lucide-react";
import * as api from "../api";
import { useTranslation } from "../i18n";
import { clearAll, dismiss, markAllRead, navigate, useNotifications, type Notif } from "../notifications";

const ICON = { info: Info, success: CheckCircle2, error: AlertTriangle, update: Download } as const;

function ago(ts: number, t: (k: string, v?: Record<string, string | number>) => string) {
  const m = Math.floor((Date.now() - ts) / 60000);
  if (m < 1) return t("notif.now");
  if (m < 60) return t("notif.minAgo", { n: m });
  const h = Math.floor(m / 60);
  return h < 24 ? t("notif.hAgo", { n: h }) : t("notif.dAgo", { n: Math.floor(h / 24) });
}

/** Dzwonek w pasku tytułu: licznik nieprzeczytanych i wysuwany panel powiadomień. */
export default function NotificationBell({ collapsed = false }: { collapsed?: boolean }) {
  const { t } = useTranslation();
  const { list, unread } = useNotifications();
  const [open, setOpen] = useState(false);
  const btn = useRef<HTMLButtonElement>(null);
  const pop = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{ right: number; bottom: number } | null>(null);

  useLayoutEffect(() => {
    if (!open) return setPos(null);
    const b = btn.current?.getBoundingClientRect();
    if (b) setPos({ right: Math.max(8, window.innerWidth - b.right), bottom: Math.max(8, window.innerHeight - b.top + 8) });
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const down = (e: MouseEvent) => {
      const n = e.target as Node;
      if (!pop.current?.contains(n) && !btn.current?.contains(n)) setOpen(false);
    };
    const key = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    document.addEventListener("mousedown", down);
    document.addEventListener("keydown", key);
    return () => {
      document.removeEventListener("mousedown", down);
      document.removeEventListener("keydown", key);
    };
  }, [open]);

  const run = (n: Notif) => {
    if (!n.action) return;
    if (n.action.kind === "url") api.openUrl(n.action.target).catch(() => {});
    else navigate(n.action.target);
    setOpen(false);
  };

  return (
    <>
      <button
        ref={btn}
        className="side-new side-bell"
        title={t("notif.title")}
        aria-label={t("notif.title")}
        onClick={() => {
          setOpen((o) => !o);
        }}
      >
        <Bell size={18} />
        {!collapsed && <span>{t("notif.title")}</span>}
        {unread > 0 && <span className="bell-badge">{unread > 99 ? "99+" : unread}</span>}
      </button>
      {open &&
        createPortal(
          <div ref={pop} className="notif-pop" style={{ right: pos?.right ?? 8, bottom: pos?.bottom ?? 80, visibility: pos ? "visible" : "hidden" }}>
            <header>
              <b>{t("notif.title")}</b>
              <div className="btn-row">
                {unread > 0 && (
                  <button className="link" onClick={markAllRead}>{t("notif.markRead")}</button>
                )}
                {list.length > 0 && (
                  <button className="x" title={t("notif.clear")} onClick={clearAll}><Trash2 size={14} /></button>
                )}
              </div>
            </header>
            <div className="notif-list">
              {list.length === 0 && <div className="muted pad">{t("notif.empty")}</div>}
              {list.map((n) => {
                const Ico = ICON[n.level];
                return (
                  <div key={n.id} className={`notif ${n.read ? "" : "unread"} ${n.level}`}>
                    <Ico size={16} className="notif-ic" />
                    <div className="notif-text">
                      <b>{n.title}</b>
                      {n.body && <small className="muted">{n.body}</small>}
                      <small className="muted">{ago(n.ts, t)}</small>
                      {n.action && (
                        <button className="primary sm" onClick={() => run(n)}>{n.action.label}</button>
                      )}
                    </div>
                    <button className="x" aria-label={t("common.remove")} onClick={() => dismiss(n.id)}><X size={14} /></button>
                  </div>
                );
              })}
            </div>
          </div>,
          document.body,
        )}
    </>
  );
}
