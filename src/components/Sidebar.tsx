import { useEffect, useState } from "react";
import { ArrowLeftRight, History, ChevronDown, ChevronLeft, ChevronRight, ArrowDown, ArrowUp, ChevronUp, Circle, Coffee, Compass, Download, Heart, LayoutDashboard, Orbit, Images, FileText, Newspaper, Info, Layers, Loader2, Plus, Settings, Terminal, Users, type LucideIcon } from "lucide-react";
import { useQueue } from "../queue";
import type { ProgressView } from "./TopBar";
import logo from "../assets/Octopus_logo.png";
import type { AccountView } from "../api";
import { useTranslation } from "../i18n";
import { versionLabel } from "../util";
import NotificationBell from "./NotificationBell";
import ProfileModal from "./ProfileModal";
import SkinHead from "./SkinHead";
import BrandPanel from "./BrandPanel";

export type Tab = "home" | "instances" | "browse" | "settings" | "console" | "accounts" | "about" | "news" | "screenshots" | "logs" | "octohub" | "friends";
type NavTab = Exclude<Tab, "accounts">;

const ICONS: Record<NavTab, LucideIcon> = {
  home: LayoutDashboard,
  instances: Layers,
  browse: Compass,
  octohub: Orbit,
  news: Newspaper,
  screenshots: Images,
  logs: FileText,
  settings: Settings,
  console: Terminal,
  about: Info,
  friends: Users,
};

/** Grupy nawigacji: rozgrywka / zrzuty, logi i konsola / aktualności / ustawienia i o programie. */
const GROUPS: { id: string; items: NavTab[] }[] = [
  { id: "play", items: ["home", "instances", "browse", "octohub", "friends"] },
  { id: "media", items: ["screenshots", "logs", "console"] },
  { id: "info", items: ["news"] },
  { id: "app", items: ["settings", "about"] },
];

/**
 * Testowe przyciski wsparcia: dwa w jednym rzędzie, najechany rozszerza się, drugi zwęża do kafelka.
 * To atrapy – żadnych linków, nawigacji ani zapytań sieciowych; klik pokazuje tylko lokalny komunikat.
 */
function SupportButtons() {
  const { t } = useTranslation();
  const [hover, setHover] = useState<"kofi" | "patreon" | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const items = [
    { id: "kofi" as const, label: "Ko-fi", Ico: Coffee },
    { id: "patreon" as const, label: "Patreon", Ico: Heart },
  ];
  return (
    <div className="sup-wrap">
      <div className="sup-row" onMouseLeave={() => setHover(null)}>
        {items.map(({ id, label, Ico }) => (
          <button
            key={id}
            type="button"
            className={`sup-btn ${id} ${hover === id ? "grow" : hover ? "shrink" : ""}`}
            title={`${label} – ${t("support.testOnly")}`}
            aria-label={`${label} (${t("support.testOnly")})`}
            onMouseEnter={() => setHover(id)}
            onFocus={() => setHover(id)}
            onBlur={() => setHover(null)}
            onClick={() => {
              setNote(label);
              window.setTimeout(() => setNote((n) => (n === label ? null : n)), 2200);
            }}
          >
            <Ico size={16} />
            <span className="sup-label">{label}</span>
          </button>
        ))}
      </div>
      {note && <small className="muted sup-note" role="status">{t("support.note", { name: note })}</small>}
    </div>
  );
}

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
  navLocked,
  version,
  progress,
  installingName,
  badges,
  octohub,
  showSupport,
  friends,
}: {
  tab: Tab;
  onTab: (t: Tab) => void;
  unread: number;
  running: boolean;
  accountName: string;
  account: AccountView | null;
  onAccount: () => void;
  onNew: () => void;
  /** Kreator lub ekran startowy aktywny – logo i wersja są bierne (bez nawigacji pod spodem). */
  navLocked: boolean;
  version: string;
  progress: ProgressView | null;
  /** Nazwa profilu, którego gra/loader jest właśnie instalowany (przy starcie gry). */
  installingName: string | null;
  /** Znaczniki nieprzeczytanych wpisów przy pozycjach nawigacji. */
  badges: Partial<Record<NavTab, boolean>>;
  /** Eksperymentalny OctoHub włączony: zastępuje przeglądarkę treści w nawigacji. */
  octohub: boolean;
  /** Testowe przyciski Ko-fi / Patreon (Funkcje, domyślnie wyłączone). */
  showSupport: boolean;
  /** Eksperymentalna zakładka „Znajomi”. */
  friends: boolean;
}) {
  const { t } = useTranslation();
  const { tasks, move } = useQueue();
  const [openQ, setOpenQ] = useState(false);
  const [profile, setProfile] = useState(false);
  const [brand, setBrand] = useState(false);
  // logo i wersja otwierają panel marki (nie „O programie”); podczas ekranu startowego, intro i kreatora są bierne
  useEffect(() => {
    if (navLocked) setBrand(false);
  }, [navLocked]);
  const openBrand = navLocked ? undefined : () => setBrand(true);
  const [collapsed, setCollapsed] = useState(() => localStorage.getItem(COLLAPSE_KEY) === "1");
  const toggle = () =>
    setCollapsed((c) => {
      localStorage.setItem(COLLAPSE_KEY, c ? "0" : "1");
      return !c;
    });
  const isMs = account?.kind === "microsoft";
  const status = !account ? t("account.none") : "Microsoft";

  return (
    <nav className={`sidebar ${collapsed ? "collapsed" : ""}`}>
      <div className="side-brand">
        <img className={`side-logo ${navLocked ? "" : "clickable"}`} src={logo} alt="Octopus Launcher" draggable={false} onClick={openBrand} title={navLocked ? undefined : "Octopus Launcher"} />
        {!collapsed && (
          <div className="brand-text">
            <span className="brand-name">Octopus Launcher</span>
            <button className="side-ver" disabled={navLocked} onClick={openBrand} title="Octopus Launcher">v{versionLabel(version)}</button>
          </div>
        )}
      </div>

      <div className="side-tabs">
        {GROUPS.map((g) => (
          <div key={g.id} className="side-group" role="group" aria-label={t(`nav.group.${g.id}`)}>
            {collapsed ? <span className="side-sep" /> : <span className="side-group-title">{t(`nav.group.${g.id}`)}</span>}
            {g.items.filter((id) => (id !== "octohub" || octohub) && (id !== "browse" || !octohub) && (id !== "friends" || friends)).map((id) => {
              const Ico = ICONS[id];
              return (
                <button key={id} className={`side-btn ${tab === id ? "on" : ""}`} onClick={() => onTab(id)} title={t(`nav.${id}`)} aria-label={t(`nav.${id}`)}>
                  <Ico size={20} strokeWidth={1.8} />
                  {!collapsed && <span className="side-label">{t(`nav.${id}`)}</span>}
                  {badges[id] && <span className="dot new" aria-label={t("nav.new")} />}
                  {id === "console" && (running || unread > 0) && (
                    <span className={`dot ${running ? "live" : ""}`}>{!running && unread > 0 ? (unread > 99 ? "99+" : unread) : ""}</span>
                  )}
                </button>
              );
            })}
          </div>
        ))}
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
                    {waiting.map((w, k) => (
                      <li key={w.id} title={w.title}>
                        <span className="q-title">{w.title}</span>
                        <button className="q-mv" disabled={k === 0} aria-label={t("queue.up")} title={t("queue.up")} onClick={() => move(w.id, -1)}><ArrowUp size={12} /></button>
                        <button className="q-mv" disabled={k === waiting.length - 1} aria-label={t("queue.down")} title={t("queue.down")} onClick={() => move(w.id, 1)}><ArrowDown size={12} /></button>
                      </li>
                    ))}
                  </ol>
                )}
              </>
            )}
          </div>
        );
      })()}

      <div className="side-bottom">
        {showSupport && !collapsed && <SupportButtons />}
        <NotificationBell collapsed={collapsed} />
        <button className="side-new" onClick={onNew} title={t("inst.new")}>
          <Plus size={18} />
          {!collapsed && <span>{t("inst.new")}</span>}
        </button>
        <div className="acct-wrap">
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
          {!collapsed && account && (
            <button className="acct-hist" onClick={() => setProfile(true)} title={t("profile.open")} aria-label={t("profile.open")}>
              <History size={16} />
            </button>
          )}
        </div>
        <button className="side-btn side-collapse" onClick={toggle} title={collapsed ? t("nav.expand") : t("nav.collapse")} aria-label={collapsed ? t("nav.expand") : t("nav.collapse")}>
          {collapsed ? <ChevronRight size={20} strokeWidth={1.8} /> : <ChevronLeft size={20} strokeWidth={1.8} />}
          {!collapsed && <span className="side-label">{t("nav.collapse")}</span>}
        </button>
      </div>
      {profile && account && <ProfileModal account={account} onClose={() => setProfile(false)} />}
      {brand && !navLocked && <BrandPanel version={version} onClose={() => setBrand(false)} />}
    </nav>
  );
}
