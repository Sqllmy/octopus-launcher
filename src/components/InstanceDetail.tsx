import { useEffect, useState } from "react";
import { Copy, FolderOpen, Puzzle, RefreshCw, Trash2 } from "lucide-react";
import * as api from "../api";
import type { ContentKind, DirKind, Instance, JavaInstall, Settings } from "../api";
import { useTranslation } from "../i18n";
import { fmtDate, fmtPlaytime, LOADER_LABEL } from "../util";
import ContentList from "./ContentList";
import IconPicker from "./IconPicker";
import InstIcon from "./InstIcon";
import LogsPanel from "./LogsPanel";
import ScreenshotsPanel from "./ScreenshotsPanel";
import ModUpdatesModal from "./ModUpdatesModal";
import type { Phase } from "./TopBar";
import CustomSelect from "./CustomSelect";

type DTab = "overview" | "mods" | "shaders" | "packs" | "saves" | "screenshots" | "logs";

const TABS: DTab[] = ["overview", "mods", "shaders", "packs", "saves", "screenshots", "logs"];

const TAB_DIR: Record<Exclude<DTab, "overview" | "screenshots" | "logs">, { dir: DirKind; kind?: ContentKind; add?: string }> = {
  mods: { dir: "mods", kind: "mod", add: "detail.addMods" },
  shaders: { dir: "shaderpacks", kind: "shader", add: "detail.addShaders" },
  packs: { dir: "resourcepacks", kind: "resourcepack", add: "detail.addPacks" },
  saves: { dir: "saves" },
};

export default function InstanceDetail({
  inst,
  settings,
  javas,
  maxRam,
  phase,
  active,
  canPlay,
  refreshKey,
  onBack,
  onPlay,
  onChange,
  onDelete,
  onDuplicate,
  onAdd,
  onChanged,
  updCount,
  onUpdCount,
}: {
  inst: Instance;
  settings: Settings;
  javas: JavaInstall[];
  maxRam: number;
  phase: Phase;
  active: boolean;
  canPlay: boolean;
  refreshKey: number;
  onBack: () => void;
  onPlay: () => void;
  onChange: (i: Instance) => void;
  onDelete: () => void;
  onDuplicate: () => void;
  onAdd: (kind: ContentKind) => void;
  onChanged: () => void;
  updCount?: number;
  onUpdCount: (id: string, n: number) => void;
}) {
  const { t, lang } = useTranslation();
  const [tab, setTab] = useState<DTab>("overview");
  const [confirmDel, setConfirmDel] = useState(false);
  const [compact, setCompact] = useState(false);
  const [showUpd, setShowUpd] = useState(false);

  // liczba dostępnych aktualizacji modów (cicho, w tle) – do plakietki przy przycisku
  useEffect(() => {
    if (inst.loader === "vanilla") return;
    let live = true;
    api
      .checkModUpdates([inst.id])
      .then((r) => live && r[0] && !r[0].error && onUpdCount(inst.id, r[0].updates.length))
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [inst.id, refreshKey]);
  const c = inst.color || "#e12525";
  const ram = inst.ramGb ?? settings.ramGb;
  const overridden =
    inst.ramGb != null || inst.javaPath != null || inst.ramMinGb != null || inst.jvmArgs != null || inst.windowWidth != null || inst.windowHeight != null || inst.fullscreen != null;
  const useGlobal = (on: boolean) =>
    onChange(
      on
        ? { ...inst, ramGb: null, javaPath: null, ramMinGb: null, jvmArgs: null, windowWidth: null, windowHeight: null, fullscreen: null }
        : { ...inst, ramGb: settings.ramGb, ramMinGb: settings.ramMinGb, jvmArgs: settings.jvmArgs, javaPath: settings.javaPath ?? "", windowWidth: settings.windowWidth, windowHeight: settings.windowHeight, fullscreen: settings.fullscreen },
    );
  const fs = inst.fullscreen ?? settings.fullscreen;
  const state = active ? phase : "idle";
  const modded = inst.loader !== "vanilla";

  return (
    <div className="page" style={{ ["--c" as string]: c }} onScroll={(e) => setCompact((e.currentTarget as HTMLDivElement).scrollTop > 60)}>
      <button className="link back" onClick={onBack}>
        ‹ {t("detail.allInstances")}
      </button>

      <div className={`detail-hero panel ${compact ? "compact" : ""}`}>
        <div className="hero-banner">
          <div className={`hero-icon ${inst.iconData ? "img" : ""}`}>
            <InstIcon inst={inst} size={compact ? 44 : 84} radius={compact ? 12 : 22} />
          </div>
          <div className="hero-text">
            <h1>{inst.name}</h1>
            <div className="tags">
              <span className="tag">Minecraft {inst.mcVersion}</span>
              <span className="tag">{LOADER_LABEL[inst.loader]}</span>
              <span className="tag">⏱ {fmtPlaytime(inst.playtimeSecs)}</span>
              <span className="tag"><Puzzle size={13} className="ic" />{t("detail.modsCount", { n: inst.modsCount ?? 0 })}</span>
            </div>
          </div>
          <div className="hero-actions">
          {modded && (
            <button className="ghost upd-btn" onClick={() => setShowUpd(true)} title={t("upd.check")}>
              <RefreshCw size={15} className="ic" />{t("upd.short")}
              {!!updCount && <span className="upd-count">{updCount}</span>}
            </button>
          )}
          <button className={`play ${state}`} disabled={!canPlay} onClick={onPlay}>
            {state === "installing" && <span className="spinner" />}
            {state === "idle" && t("play.playBig")}
            {state === "installing" && t("play.preparing")}
            {state === "running" && t("play.stopBig")}
          </button>
          </div>
        </div>
        <nav className="tabs">
          {TABS.map((id) => (
            <button key={id} className={tab === id ? "on" : ""} onClick={() => setTab(id)}>
              {t(`detail.tab.${id}`)}
            </button>
          ))}
        </nav>
      </div>

      {showUpd && (
        <ModUpdatesModal
          instances={[inst]}
          initialIds={[inst.id]}
          onCounts={onUpdCount}
          onChanged={onChanged}
          onClose={() => setShowUpd(false)}
        />
      )}
      <div className="tab-body" key={tab}>
        {tab === "overview" && (
          <div className="overview">
            <section className="panel pad-lg">
              <h3>{t("detail.launchSettings")}</h3>
              <label className="field">
                <span>{t("detail.name")}</span>
                <input value={inst.name} maxLength={40} onChange={(e) => onChange({ ...inst, name: e.target.value })} />
              </label>
              <label className="check">
                <input type="checkbox" checked={!overridden} onChange={(e) => useGlobal(e.target.checked)} />
                {t("global.useGlobal")}
              </label>
              {!overridden && (
                <small className="muted">
                  {t("global.current", { ram: settings.ramGb, min: settings.ramMinGb })}
                </small>
              )}
              {overridden && (
                <>
                  <label className="field">
                    <span>
                      {t("detail.ram")} <b className="accent">{ram} GB</b>
                    </span>
                    <input type="range" min={1} max={maxRam} value={Math.min(ram, maxRam)} onChange={(e) => onChange({ ...inst, ramGb: Number(e.target.value) })} />
                  </label>
                  <label className="field">
                    <span>
                      {t("global.ramMin")} <b className="accent">{Math.min(inst.ramMinGb ?? settings.ramMinGb, ram)} GB</b>
                    </span>
                    <input type="range" min={1} max={Math.max(1, Math.min(ram, maxRam))} value={Math.min(inst.ramMinGb ?? settings.ramMinGb, ram, maxRam)} onChange={(e) => onChange({ ...inst, ramMinGb: Number(e.target.value) })} />
                  </label>
                  <label className="field">
                    <span>Java</span>
                    <CustomSelect value={inst.javaPath ?? ""} onChange={(e) => onChange({ ...inst, javaPath: e.target.value || null })}>
                      <option value="">{t("detail.javaAuto")}</option>
                      {javas.map((j) => (
                        <option key={j.path} value={j.path}>
                          Java {j.major} — {j.managed ? t("java.launcher") : t("java.system")}
                        </option>
                      ))}
                    </CustomSelect>
                  </label>
                  <label className="field">
                    <span>{t("settings.perf.jvmArgs")}</span>
                    <input spellCheck={false} placeholder="-XX:+UseG1GC" value={inst.jvmArgs ?? settings.jvmArgs} onChange={(e) => onChange({ ...inst, jvmArgs: e.target.value })} />
                  </label>
                  <label className="check">
                    <input type="checkbox" checked={fs} onChange={(e) => onChange({ ...inst, fullscreen: e.target.checked })} />
                    {t("global.fullscreen")}
                  </label>
                  <div className="field">
                    <span>{t("global.resolution")}</span>
                    <div className="btn-row">
                      <input type="number" min={0} max={7680} disabled={fs} placeholder="1280" value={(inst.windowWidth ?? settings.windowWidth) || ""} onChange={(e) => onChange({ ...inst, windowWidth: Number(e.target.value) || 0 })} />
                      <span className="muted">×</span>
                      <input type="number" min={0} max={4320} disabled={fs} placeholder="720" value={(inst.windowHeight ?? settings.windowHeight) || ""} onChange={(e) => onChange({ ...inst, windowHeight: Number(e.target.value) || 0 })} />
                    </div>
                  </div>
                </>
              )}
              <div className="field">
                <span>{t("icon.title")}</span>
                <IconPicker
                  icon={inst.icon}
                  hasImage={!!inst.iconData}
                  onEmoji={(e) => onChange({ ...inst, icon: e, iconData: null })}
                  onFile={(d) => api.setInstanceIcon(inst.id, d).then(() => onChange({ ...inst, iconData: d })).catch(() => {})}
                  onClearImage={() => {
                    if (inst.iconData) api.clearInstanceIcon(inst.id).catch(() => {});
                  }}
                />
              </div>
            </section>

            <section className="panel pad-lg">
              <h3>{t("detail.info")}</h3>
              <dl className="facts">
                <dt>{t("detail.created")}</dt>
                <dd>{fmtDate(inst.created, lang)}</dd>
                <dt>{t("detail.lastPlayed")}</dt>
                <dd>{fmtDate(inst.lastPlayed, lang)}</dd>
                <dt>{t("inst.playtime")}</dt>
                <dd>{fmtPlaytime(inst.playtimeSecs)}</dd>
                <dt>{t("detail.dir")}</dt>
                <dd className="mono">instances/{inst.id}</dd>
              </dl>
              <div className="btn-row">
                <button className="ghost" onClick={() => api.openInstanceDir(inst.id)}>
                  <FolderOpen size={15} className="ic" />{t("detail.openFolder")}
                </button>
                <button className="ghost" onClick={onDuplicate} disabled={phase !== "idle"}>
                  <Copy size={15} className="ic" />{t("detail.duplicate")}
                </button>
                {confirmDel ? (
                  <button className="ghost danger" onClick={onDelete}>
                    {t("detail.confirmDelete")}
                  </button>
                ) : (
                  <button className="ghost" onClick={() => setConfirmDel(true)} disabled={phase !== "idle"}>
                    <Trash2 size={15} className="ic" />{t("detail.delete")}
                  </button>
                )}
              </div>
            </section>
          </div>
        )}

        {tab === "screenshots" && <ScreenshotsPanel instanceId={inst.id} />}
        {tab === "logs" && <LogsPanel instanceId={inst.id} />}
        {tab !== "overview" && tab !== "screenshots" && tab !== "logs" && (
          <ContentList
            inst={inst}
            instanceId={inst.id}
            dir={TAB_DIR[tab].dir}
            addLabel={TAB_DIR[tab].add ? t(TAB_DIR[tab].add!) : undefined}
            canAdd={TAB_DIR[tab].kind === "mod" ? modded : true}
            refreshKey={refreshKey}
            onAdd={() => TAB_DIR[tab].kind && onAdd(TAB_DIR[tab].kind!)}
            onChanged={onChanged}
          />
        )}
      </div>
    </div>
  );
}
