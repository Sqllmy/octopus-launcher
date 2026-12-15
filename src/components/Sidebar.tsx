import { useState } from "react";
import { ArrowLeftRight, ChevronDown, ChevronLeft, ChevronRight, ChevronUp, Circle, Compass, Download, Images, Info, Layers, Loader2, Milestone, Plus, Settings, Terminal, type LucideIcon } from "lucide-react";
import { useQueue } from "../queue";
import type { ProgressView } from "./TopBar";
import logo from "../assets/Octopus_logo.png";
import type { AccountView } from "../api";
import { useTranslation } from "../i18n";
import NotificationBell from "./NotificationBell";
import SkinHead from "./SkinHead";

export type Tab = "instances" | "browse" | "settings" | "console" | "accounts" | "about" | "roadmap" | "media";
type NavTab = Exclude<Tab, "accounts">;

const ICONS: Record<NavTab, LucideIcon> = {
  instances: Layers,
  browse: Compass,
  roadmap: Milestone,
  media: Images,
  settings: Settings,
  console: Terminal,
  about: Info,
};

const COLLAPSE_KEY = "octopus.sidebarCollapsed";

export default function Sidebar({
  tab,
  onTab,
  unread,
  running,
  accountName,
  account,
  onAccount,
  onNew,
  onAbout,
  version,
  progress,
  installingName,
}: {
  tab: Tab;
  onTab: (t: Tab) => void;
  unread: number;
  running: boolean;
  accountName: string;
  account: AccountView | null;
  onAccount: () => void;
  onNew: () => void;
  onAbout: () => void;
  version: string;
  progress: ProgressView | null;
  /** Nazwa profilu, którego gra/loader jest właśnie instalowany (przy starcie gry). */
  installingName: string | null;
}) {
  const { t } = useTranslation();
  const { tasks } = useQueue();
  const [openQ, setOpenQ] = useState(false);
  const [collapsed, setCollapsed] = useState(() => localStorage.getItem(COLLAPSE_KEY) === "1");
  const toggle = () =>
    setCollapsed((c) => {
      localStorage.setItem(COLLAPSE_KEY, c ? "0" : "1");
      return !c;
    });
  const isMs = account?.kind === "microsoft";
  const status = !account ? t("account.none") : isMs ? "Microsoft" : t("account.offline");

  return (
    <nav className={`sidebar ${collapsed ? "collapsed" : ""}`}>
      <div className="side-brand">
        <img className="side-logo clickable" src={logo} alt="Octopus Launcher" draggable={false} onClick={onAbout} title={t("about.title")} />
        {!collapsed && (
          <div className="brand-text">
            <span className="brand-name">Octopus Launcher</span>
            <button className="side-ver" onClick={onAbout} title={t("about.title")}>v{version}</button>
          </div>
        )}
      </div>

      <div className="side-tabs">
        {(Object.keys(ICONS) as NavTab[]).map((id) => (
          <button key={id} className={`side-btn ${tab === id ? "on" : ""}`} onClick={() => onTab(id)} title={t(`nav.${id}`)} aria-label={t(`nav.${id}`)}>
            {(() => {
              const Ico = ICONS[id];
              return <Ico size={20} strokeWidth={1.8} />;
            })()}
            {!collapsed && <span className="side-label">{t(`nav.${id}`)}</span>}
            {id === "console" && (running || unread > 0) && (
              <span className={`dot ${running ? "live" : ""}`}>{!running && unread > 0 ? (unread > 99 ? "99+" : unread) : ""}</span>
            )}
          </button>
        ))}
        <button className="side-btn side-collapse" onClick={toggle} title={collapsed ? t("nav.expand") : t("nav.collapse")} aria-label={collapsed ? t("nav.expand") : t("nav.collapse")}>
          {collapsed ? <ChevronRight size={20} strokeWidth={1.8} /> : <ChevronLeft size={20} strokeWidth={1.8} />}
          {!collapsed && <span className="side-label">{t("nav.collapse")}</span>}
        </button>
      </div>

      {(tasks.length > 0 || installingName) && (() => {
        const running = tasks.find((x) => x.status === "running");
        const waiting = tasks.filter((x) => x.status === "queued");
        const title = running?.title ?? (installingName ? t("queue.installingGame", { name: installingName }) : (waiting[0]?.title ?? ""));
        const pct = progress && progress.bytesTotal > 0 ? Math.round((progress.bytesDone / progress.bytesTotal) * 100) : progress && progress.total > 0 ? Math.round((progress.done / progress.total) * 100) : 0;
        const active = !!running || !!installingName;
        return (
          <div className={`queue-panel ${collapsed ? "mini" : ""}`} title={collapsed ? `${title} (${tasks.length})` : undefined}>
            {collapsed ? (
              <span className="queue-mini">
                <Download size={18} />
                {tasks.length > 0 && <b>{tasks.length}</b>}
              </span>
            ) : (
              <>
                <div className="queue-head">
                  {active ? <Loader2 size={15} className="spin-ic" /> : <Download size={15} />}
                  <span>{t("queue.title")}</span>
                  {waiting.length > 0 && (
                    <button className="queue-count" onClick={() => setOpenQ((o) => !o)} aria-label={t("queue.waiting", { n: waiting.length })}>
                      {t("queue.waiting", { n: waiting.length })}
                      {openQ ? <ChevronUp size={13} /> : <ChevronDown size={13} />}
                    </button>
                  )}
                </div>
                <div className="queue-name" title={title}>{title}</div>
                {active && (
                  <>
                    <div className="bar">
                      <div className={`fill ${progress ? "" : "indeterminate"}`} style={{ width: progress ? `${pct}%` : undefined }} />
                    </div>
                    <small className="muted">{progress ? `${progress.done}/${progress.total} · ${pct}%` : t("top.preparing")}</small>
                  </>
                )}
                {openQ && waiting.length > 0 && (
                  <ol className="queue-list">
                    {waiting.map((w) => (
                      <li key={w.id} title={w.title}>{w.title}</li>
                    ))}
                  </ol>
                )}
              </>
            )}
          </div>
        );
      })()}

      <div className="side-bottom">
        <NotificationBell collapsed={collapsed} />
        <button className="side-new" onClick={onNew} title={t("inst.new")}>
          <Plus size={18} />
          {!collapsed && <span>{t("inst.new")}</span>}
        </button>
        <button className={`acct-card-side ${tab === "accounts" ? "on" : ""}`} onClick={onAccount} title={`${accountName} · ${status}`}>
          <SkinHead account={account} name={accountName} size={34} />
          {!collapsed && (
            <>
              <span className="acct-info">
                <b>{accountName}</b>
                <small className={isMs ? "ms" : ""}><Circle size={8} fill="currentColor" className="ic" />{status}</small>
              </span>
              <span className="acct-switch" aria-label={t("account.switch")}><ArrowLeftRight size={15} /></span>
            </>
          )}
        </button>
      </div>
    </nav>
  );
}
