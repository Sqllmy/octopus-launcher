import { useEffect, useState } from "react";
import { Bell, Coffee, Download, Eraser, Gamepad2, Info, Palette, FolderOpen, Package, Plug, SlidersHorizontal, Stethoscope, X, type LucideIcon } from "lucide-react";
import * as api from "../api";
import type { AccountView, AppInfo, JavaInstall, JavaProgress, LogLine, Settings } from "../api";
import { useTranslation } from "../i18n";
import { fmtSize } from "../util";
import SkinHead from "./SkinHead";
import ThemeSettings from "./ThemeSettings";
import LanguagePicker from "./LanguagePicker";
import { UI_SCALES } from "../uiScale";
import LocaleTools from "./LocaleTools";
import type { CustomTheme } from "../theme";
import CustomSelect from "./CustomSelect";
import AboutPanel from "./AboutPanel";
import NotificationSettings from "./NotificationSettings";
import FactoryReset from "./FactoryReset";
import { FeaturesPanels } from "./FeaturesView";
import GlobalGameSettings from "./GlobalGameSettings";
import UpdatesPanel, { type UpdateState } from "./UpdatesPanel";

export type Section = "general" | "java" | "game" | "updates" | "notifications" | "integrations" | "features" | "diagnostics" | "about";
const SECTIONS: { id: Section; icon: LucideIcon }[] = [
  { id: "general", icon: Palette },
  { id: "java", icon: Coffee },
  { id: "game", icon: Gamepad2 },
  { id: "updates", icon: Download },
  { id: "notifications", icon: Bell },
  { id: "integrations", icon: Plug },
  { id: "features", icon: SlidersHorizontal },
  { id: "diagnostics", icon: Stethoscope },
  { id: "about", icon: Info },
];

export const RUNTIMES = [25, 21, 17, 16, 8];
const JVM_PRESETS = [
  { id: "aikar", args: "-XX:+ParallelRefProcEnabled -XX:+DisableExplicitGC -XX:+AlwaysPreTouch" },
  { id: "shenandoah", args: "-XX:+UseShenandoahGC" },
  { id: "zgc", args: "-XX:+UseZGC -XX:+ZGenerational" },
];

export function RuntimeRow({
  major,
  installed,
  progress,
  onInstall,
  onRemove,
}: {
  major: number;
  installed: JavaInstall | undefined;
  progress: JavaProgress | undefined;
  onInstall: () => void;
  onRemove: () => void;
}) {
  const { t } = useTranslation();
  const busy = progress && (progress.stage === "download" || progress.stage === "extract");
  const pct = progress && progress.total > 0 ? Math.round((progress.done / progress.total) * 100) : 0;
  const label =
    progress?.stage === "download"
      ? `${t("settings.java.downloading")} ${progress.total ? pct + "%" : "…"}`
      : progress?.stage === "extract"
        ? `${t("settings.java.extracting")} ${progress.total ? pct + "%" : "…"}`
        : "";
  return (
    <div className="rt-row">
      <div className="rt-main">
        <b>Java {major}</b>
        <small className="muted">{installed ? `Temurin ${installed.version}` : t("settings.java.notInstalled")}</small>
        {busy && (
          <div className="bar">
            <div className={`fill ${progress.total ? "" : "indeterminate"}`} style={{ width: progress.total ? `${pct}%` : undefined }} />
          </div>
        )}
      </div>
      {busy ? (
        <span className="muted small nowrap">{label}</span>
      ) : installed ? (
        <button className="ghost" onClick={onRemove}>
          {t("common.remove")}
        </button>
      ) : (
        <button className="primary sm" onClick={onInstall}>
          {t("common.download")}
        </button>
      )}
    </div>
  );
}

export default function SettingsView({
  settings,
  javas,
  javaProgress,
  maxRam,
  account,
  customThemes,
  onReloadThemes,
  logs,
  onChange,
  onInstallJava,
  onRemoveJava,
  onManageAccount,
  section,
  onSection,
  update,
}: {
  settings: Settings;
  javas: JavaInstall[];
  javaProgress: Record<number, JavaProgress>;
  maxRam: number;
  account: AccountView | null;
  customThemes: CustomTheme[];
  onReloadThemes: () => void;
  logs: LogLine[];
  onChange: (patch: Partial<Settings>) => void;
  onInstallJava: (major: number) => void;
  onRemoveJava: (major: number) => void;
  onManageAccount: () => void;
  section: Section;
  onSection: (s: Section) => void;
  update: UpdateState;
}) {
  const { t, languages, setLanguage, lang } = useTranslation();
  const setSection = onSection;
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const system = javas.filter((j) => !j.managed);

  useEffect(() => {
    api.appInfo().then(setInfo).catch(() => {});
  }, []);
  useEffect(() => setMsg(null), [section]);

  const doClearCache = async () => {
    setBusy(true);
    try {
      const freed = await api.clearCache();
      setMsg({ ok: true, text: t("settings.int.cacheCleared", { size: fmtSize(freed) }) });
    } catch (e) {
      setMsg({ ok: false, text: String(e) });
    } finally {
      setBusy(false);
    }
  };

  const doExport = async () => {
    setBusy(true);
    try {
      const path = await api.exportLogs(logs.map((l) => `[${l.source}] ${l.message}`));
      setMsg({ ok: true, text: t("settings.diag.exported", { path }) });
      api.openDataDir("exports").catch(() => {});
    } catch (e) {
      setMsg({ ok: false, text: String(e) });
    } finally {
      setBusy(false);
    }
  };

  const addPreset = (args: string) => {
    const cur = settings.jvmArgs.trim();
    if (!cur.includes(args)) onChange({ jvmArgs: (cur + " " + args).trim() });
  };

  return (
    <div className="page">
      <div className="section-head">
        <h1>{t("settings.title")}</h1>
      </div>
      <div className="settings-layout">
        <nav className="settings-nav panel">
          {SECTIONS.map((s) => (
            <button key={s.id} className={section === s.id ? "on" : ""} onClick={() => setSection(s.id)}>
              <s.icon size={16} />
              {t(`settings.section.${s.id}`)}
            </button>
          ))}
        </nav>

        <div className="settings-body" key={section}>
          {section === "general" && (
            <>
              <section className="panel pad-lg">
                <h3>{t("settings.gen.sidebar")}</h3>
                <div className="exp-row">
                  <span>
                    <b>{t("settings.gen.sidebarSide")}</b>
                    <small className="muted">{t("settings.gen.sidebarSideHint")}</small>
                  </span>
                  <div className="seg">
                    {(["left", "right"] as const).map((v) => (
                      <button key={v} className={settings.sidebarSide === v ? "on" : ""} onClick={() => onChange({ sidebarSide: v })}>{t(`settings.gen.side.${v}`)}</button>
                    ))}
                  </div>
                </div>
              </section>
              <section className="panel pad-lg">
                <h3>{t("settings.gen.language")}</h3>
                <div className="field">
                  <span>{t("settings.gen.interfaceLanguage")}</span>
                  <LanguagePicker
                    value={settings.language}
                    languages={languages}
                    autoLabel={t("settings.gen.auto")}
                    onChange={(code) => {
                      onChange({ language: code });
                      setLanguage(code);
                    }}
                  />
                  <small className="muted">{t("settings.gen.languageHint", { lang })}</small>
                </div>
                <LocaleTools />
              </section>

              {import.meta.env.DEV && (
                <section className="panel pad-lg">
                  <h3>{t("settings.dev.intro")}</h3>
                  <small className="muted">{t("settings.dev.introHint")}</small>
                  <div className="btn-row">
                    <button className="ghost" onClick={() => { onChange({ introCompleted: false }); window.dispatchEvent(new Event("octopus:intro")); }}>{t("settings.dev.introShow")}</button>
                    <button className="ghost" onClick={() => onChange({ introCompleted: false })}>{t("settings.dev.introReset")}</button>
                  </div>
                </section>
              )}

              <FactoryReset />

              <ThemeSettings theme={settings.theme} customs={customThemes} onTheme={(id) => onChange({ theme: id })} onReload={onReloadThemes} />

              <section className="panel pad-lg">
                <h3>{t("settings.gen.dataDir")}</h3>
                <div className="field">
                  <span>{t("settings.gen.dataDirPath")}</span>
                  <code className="mono path-box">{info?.dataDir ?? "…"}</code>
                </div>
                <div className="folder-list">
                  {(["", "instances", "runtime", "custom", "cache", "exports"] as const).map((f) => (
                    <div key={f || "root"} className="folder-row">
                      <div className="acct-text">
                        <code>{f ? `${f}/` : "./"}</code>
                        <small className="muted">{t(`folders.${f || "root"}`)}</small>
                      </div>
                      <button className="ghost sm" onClick={() => api.openDataDir(f).catch(() => {})}>
                        <FolderOpen size={14} className="ic" />{t("settings.gen.openFolder")}
                      </button>
                    </div>
                  ))}
                </div>
              </section>

              <section className="panel pad-lg">
                <h3>{t("settings.gen.scale")}</h3>
                <small className="muted">{t("settings.gen.scaleHint")}</small>
                <div className="seg scale-seg" role="radiogroup" aria-label={t("settings.gen.scale")}>
                  <button role="radio" aria-checked={settings.uiScale === 0} className={settings.uiScale === 0 ? "on" : ""} onClick={() => onChange({ uiScale: 0 })}>{t("settings.gen.scaleAuto")}</button>
                  {UI_SCALES.map((v) => (
                    <button key={v} role="radio" aria-checked={settings.uiScale === v} className={settings.uiScale === v ? "on" : ""} onClick={() => onChange({ uiScale: v })}>{v}%</button>
                  ))}
                </div>
              </section>

              <section className="panel pad-lg">
                <h3>{t("settings.gen.queue")}</h3>
                <label className="field">
                  <span>{t("settings.gen.queueMode")}</span>
                  <CustomSelect value={settings.queueMode} onChange={(e) => onChange({ queueMode: e.target.value as Settings["queueMode"] })}>
                    <option value="fifo">{t("settings.gen.queueFifo")}</option>
                    <option value="lifo">{t("settings.gen.queueLifo")}</option>
                  </CustomSelect>
                </label>
                <small className="muted">{t("settings.gen.queueHint")}</small>
              </section>
            </>
          )}

          {section === "updates" && <UpdatesPanel settings={settings} info={info} u={update} onChange={onChange} />}
          {section === "notifications" && <NotificationSettings settings={settings} onChange={onChange} />}
          {section === "about" && <AboutPanel info={info} settings={settings} u={update} />}

          {section === "java" && (
            <>
              <section className="panel pad-lg">
                <h3>{t("global.title")}</h3>
                <p className="muted small">{t("global.hint")}</p>
              </section>

              <section className="panel pad-lg">
                <h3>{t("settings.java.runtimes")}</h3>
                <p className="muted small">{t("settings.java.runtimesHint")}</p>
                <div className="rt-list">
                  {RUNTIMES.map((m) => (
                    <RuntimeRow
                      key={m}
                      major={m}
                      installed={javas.find((j) => j.managed && j.major === m)}
                      progress={javaProgress[m]}
                      onInstall={() => onInstallJava(m)}
                      onRemove={() => onRemoveJava(m)}
                    />
                  ))}
                </div>
                <div className="field">
                  <span>{t("settings.java.detected")}</span>
                  {system.length === 0 && <small className="muted">{t("settings.java.none")}</small>}
                  {system.map((j) => (
                    <div key={j.path} className="sys-java">
                      <b>Java {j.major}</b>
                      <small className="muted mono">{j.path}</small>
                    </div>
                  ))}
                </div>
                <label className="field">
                  <span>{t("settings.java.default")}</span>
                  <CustomSelect
                    value={javas.some((j) => j.path === settings.javaPath) ? settings.javaPath! : ""}
                    onChange={(e) => onChange({ javaPath: e.target.value || null })}
                  >
                    <option value="">{t("settings.java.auto")}</option>
                    {javas.map((j) => (
                      <option key={j.path} value={j.path}>
                        Java {j.major} — {j.managed ? t("java.launcher") : t("java.system")}
                      </option>
                    ))}
                  </CustomSelect>
                  <input placeholder={t("settings.java.customPath")} value={settings.javaPath ?? ""} onChange={(e) => onChange({ javaPath: e.target.value || null })} />
                </label>
              </section>

              <section className="panel pad-lg">
                <h3>{t("settings.perf.ram")}</h3>
                <label className="field">
                  <span>
                    RAM <b className="accent">{settings.ramGb} GB</b>
                  </span>
                  <input type="range" min={1} max={maxRam} step={1} value={Math.min(settings.ramGb, maxRam)} onChange={(e) => onChange({ ramGb: Number(e.target.value) })} />
                  <small className="muted">{t("settings.perf.ramHint", { max: maxRam })}</small>
                </label>
                <label className="field">
                  <span>
                    {t("global.ramMin")} <b className="accent">{Math.min(settings.ramMinGb, settings.ramGb)} GB</b>
                  </span>
                  <input type="range" min={1} max={Math.max(1, Math.min(settings.ramGb, maxRam))} step={1} value={Math.min(settings.ramMinGb, settings.ramGb, maxRam)} onChange={(e) => onChange({ ramMinGb: Number(e.target.value) })} />
                </label>
              </section>

              <section className="panel pad-lg">
                <h3>{t("global.window")}</h3>
                <label className="check">
                  <input type="checkbox" checked={settings.fullscreen} onChange={(e) => onChange({ fullscreen: e.target.checked })} />
                  {t("global.fullscreen")}
                </label>
                <div className="field">
                  <span>{t("global.resolution")}</span>
                  <div className="btn-row">
                    <input type="number" min={0} max={7680} disabled={settings.fullscreen} placeholder="1280" value={settings.windowWidth || ""} onChange={(e) => onChange({ windowWidth: Number(e.target.value) || 0 })} />
                    <span className="muted">×</span>
                    <input type="number" min={0} max={4320} disabled={settings.fullscreen} placeholder="720" value={settings.windowHeight || ""} onChange={(e) => onChange({ windowHeight: Number(e.target.value) || 0 })} />
                  </div>
                  <small className="muted">{t("global.resolutionHint")}</small>
                </div>
              </section>

              <section className="panel pad-lg">
                <h3>{t("settings.perf.jvm")}</h3>
                <label className="field">
                  <span>{t("settings.perf.jvmArgs")}</span>
                  <input placeholder="-XX:+UseG1GC -Dfoo=bar" spellCheck={false} value={settings.jvmArgs} onChange={(e) => onChange({ jvmArgs: e.target.value })} />
                  <small className="muted">{t("settings.perf.jvmHint")}</small>
                </label>
                <div className="chips">
                  {JVM_PRESETS.map((p) => (
                    <button key={p.id} className="chip" onClick={() => addPreset(p.args)} title={p.args}>
                      + {t(`settings.perf.preset.${p.id}`)}
                    </button>
                  ))}
                  {settings.jvmArgs && (
                    <button className="chip" onClick={() => onChange({ jvmArgs: "" })}>
                      <X size={13} className="ic" />{t("common.clear")}
                    </button>
                  )}
                </div>
              </section>
            </>
          )}

          {section === "integrations" && (
            <>
              <section className="panel pad-lg">
                <h3>{t("settings.int.account")}</h3>
                <div className="acct-card">
                  <SkinHead account={account} name={account?.username ?? "?"} size={44} />
                  <div className="acct-text">
                    <b>{account ? account.username : t("settings.int.notSignedIn")}</b>
                    <small className="muted mono">{account ? account.uuid : t("settings.int.signInHint")}</small>
                  </div>
                  <span className={`badge ${account ? "ok" : ""}`}>
                    {account ? t("settings.int.active") : t("settings.int.notSignedIn")}
                  </span>
                </div>
                <button className="ghost" onClick={onManageAccount}>
                  {t("settings.int.manage")}
                </button>
              </section>

              <section className="panel pad-lg">
                <h3>{t("settings.int.keys")}</h3>
                <label className="field">
                  <span>{t("settings.int.cfKey")}</span>
                  <input type="password" placeholder="$2a$10$…" value={settings.curseforgeKey} spellCheck={false} onChange={(e) => onChange({ curseforgeKey: e.target.value })} />
                </label>
                <label className="field">
                  <span>{t("settings.int.azure")}</span>
                  <input placeholder="00000000-0000-0000-0000-000000000000" value={settings.azureClientId} spellCheck={false} onChange={(e) => onChange({ azureClientId: e.target.value })} />
                  <small className="muted">{t("settings.int.azureHint")}</small>
                </label>
              </section>

              <section className="panel pad-lg">
                <h3>{t("settings.int.cache")}</h3>
                <p className="muted small">{t("settings.int.cacheHint")}</p>
                <div className="btn-row">
                  <button className="ghost" disabled={busy} onClick={doClearCache}>
                    <Eraser size={15} className="ic" />{t("settings.int.clearCache")}
                  </button>
                </div>
                {msg && <small className={msg.ok ? "ok-text" : "bad-text"}>{msg.text}</small>}
              </section>
            </>
          )}

          {section === "features" && <FeaturesPanels settings={settings} onChange={onChange} />}
          {section === "game" && <GlobalGameSettings settings={settings} onChange={onChange} />}

          {section === "diagnostics" && (
            <section className="panel pad-lg">
              <h3>{t("settings.diag.about")}</h3>
              <dl className="facts">
                <dt>{t("settings.diag.version")}</dt>
                <dd>Octopus Launcher {info?.version ?? "…"}</dd>
                <dt>{t("settings.diag.system")}</dt>
                <dd>
                  {info?.os} · {info?.arch}
                </dd>
                <dt>{t("settings.diag.channel")}</dt>
                <dd>{t(`settings.gen.channel.${settings.updateChannel}`)}</dd>
                <dt>{t("settings.gen.dataDirPath")}</dt>
                <dd className="mono">{info?.dataDir ?? "…"}</dd>
              </dl>
              <p className="muted small">{t("settings.diag.exportHint")}</p>
              <div className="btn-row">
                <button className="primary" disabled={busy} onClick={doExport}>
                  <Package size={15} className="ic" />{t("settings.diag.export")}
                </button>
                <button className="ghost" onClick={() => api.openDataDir("exports").catch(() => {})}>
                  <FolderOpen size={15} className="ic" />{t("settings.diag.openExports")}
                </button>
              </div>
              {msg && <small className={msg.ok ? "ok-text" : "bad-text"}>{msg.text}</small>}
            </section>
          )}
        </div>
      </div>
    </div>
  );
}
