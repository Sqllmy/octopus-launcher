import { useEffect, useMemo, useState } from "react";
import { Check, ChevronLeft, ChevronRight, FolderOpen } from "lucide-react";
import { listen } from "@tauri-apps/api/event";
import * as api from "../api";
import type { AccountView, DeviceCode, JavaInstall, JavaProgress, MsLogin, Settings } from "../api";
import { useTranslation } from "../i18n";
import { BASE_COLORS, BUILTIN_THEMES, type CustomTheme } from "../theme";
import logo from "../assets/Octopus_logo.png";
import CustomSelect from "./CustomSelect";
import { RUNTIMES, RuntimeRow } from "./SettingsView";
import SkinHead from "./SkinHead";
import { CHANNELS } from "./UpdatesPanel";

const STEPS = ["welcome", "theme", "account", "storage", "perf", "java", "summary"] as const;

/** Rekomendowany limit RAM dla gry na podstawie pamięci systemu. */
export function recommendedRam(totalGb: number): number {
  if (totalGb <= 4) return 2;
  if (totalGb <= 8) return 4;
  if (totalGb <= 16) return 6;
  return 8;
}

function Swatches({ c }: { c: { bg: string; panel: string; border: string; accent: string; text: string } }) {
  return (
    <span className="theme-sw" style={{ background: c.bg, borderColor: c.border }}>
      <i style={{ background: c.panel, borderColor: c.border }} />
      <i style={{ background: c.accent }} />
      <b style={{ color: c.text }}>Aa</b>
    </span>
  );
}

/** Kreator pierwszego uruchomienia: język, motyw, konto Microsoft, wydajność/aktualizacje, podsumowanie. */
export default function Onboarding({
  settings,
  onChange,
  accounts,
  onAccounts,
  maxRam,
  totalRam,
  customThemes,
  javas,
  javaProgress,
  onInstallJava,
  onRemoveJava,
  onInstancesDirChanged,
  onFinish,
}: {
  settings: Settings;
  onChange: (p: Partial<Settings>) => void;
  accounts: AccountView[];
  onAccounts: (a: AccountView[]) => void;
  maxRam: number;
  totalRam: number;
  customThemes: CustomTheme[];
  javas: JavaInstall[];
  javaProgress: Record<number, JavaProgress>;
  onInstallJava: (major: number) => void;
  onRemoveJava: (major: number) => void;
  onInstancesDirChanged: () => void;
  onFinish: () => void;
}) {
  const { t, languages, setLanguage, preference, lang } = useTranslation();
  const [step, setStep] = useState(0);
  const [wait, setWait] = useState<null | "browser" | "device">(null);
  const [code, setCode] = useState<DeviceCode | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [dataDir, setDataDir] = useState("");
  const [instDir, setInstDir] = useState("");
  const [instDirMsg, setInstDirMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const rec = Math.min(recommendedRam(totalRam), maxRam);
  const ms = accounts.find((a) => a.kind === "microsoft" && a.active) ?? accounts.find((a) => a.kind === "microsoft") ?? null;
  const id = STEPS[step];

  useEffect(() => {
    api.appInfo().then((i) => { setDataDir(i.dataDir); setInstDir(settings.instancesDir || i.instancesDir); }).catch(() => {});
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    const un = listen<MsLogin>("ms-login", async (e) => {
      setWait(null);
      setCode(null);
      if (e.payload.ok) {
        setError(null);
        onAccounts(await api.accountsList());
      } else {
        setError(e.payload.error ?? t("account.loginFailed"));
      }
    });
    return () => {
      un.then((f) => f());
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const beginBrowser = async () => {
    setError(null);
    setWait("browser");
    try {
      await api.msBeginBrowser();
    } catch (e) {
      setError(String(e));
      setWait(null);
    }
  };
  const beginDevice = async () => {
    setError(null);
    setWait("device");
    try {
      const dc = await api.msBegin();
      setCode(dc);
      api.openUrl(dc.verification_uri).catch(() => {});
    } catch (e) {
      setError(String(e));
      setWait(null);
    }
  };
  const cancel = () => {
    api.msCancel().catch(() => {});
    setWait(null);
    setCode(null);
  };

  const pickLanguage = (code: string) => {
    setLanguage(code);
    onChange({ language: code });
  };

  const themeName = useMemo(() => {
    if (settings.theme.startsWith("custom:")) return customThemes.find((c) => `custom:${c.id}` === settings.theme)?.name ?? settings.theme;
    return t(`theme.${settings.theme}`);
  }, [settings.theme, customThemes, t]);
  const langName = languages.find((l) => l.code === lang)?.name ?? lang;

  const finish = () => {
    onChange({ setupCompleted: true });
    onFinish();
  };
  const applyInstDir = async () => {
    setInstDirMsg(null);
    try {
      const dir = await api.setInstancesDir(instDir);
      setInstDir(dir);
      onChange({ instancesDir: instDir.trim() });
      onInstancesDirChanged();
      setInstDirMsg({ ok: true, text: t("wiz.storage.applied") });
    } catch (e) {
      setInstDirMsg({ ok: false, text: String(e) });
    }
  };
  const resetInstDir = async () => {
    try {
      const dir = await api.setInstancesDir("");
      setInstDir(dir);
      onChange({ instancesDir: "" });
      onInstancesDirChanged();
      setInstDirMsg({ ok: true, text: t("wiz.storage.applied") });
    } catch (e) {
      setInstDirMsg({ ok: false, text: String(e) });
    }
  };
  const ram = Math.min(settings.ramGb, maxRam);

  return (
    <div className="wizard" role="dialog" aria-modal="true">
      <div className="wizard-card panel">
        <div className="wizard-progress">
          <div className="wizard-bar"><div style={{ width: `${((step + 1) / STEPS.length) * 100}%` }} /></div>
          <small className="muted">{t("wiz.step", { n: step + 1, total: STEPS.length })}</small>
        </div>

        <div className="wizard-body" key={id}>
          {id === "welcome" && (
            <>
              <img className="wizard-logo" src={logo} alt="" draggable={false} />
              <h1>{t("wiz.welcome.title")}</h1>
              <p className="muted">{t("wiz.welcome.text")}</p>
              <label className="field wizard-field">
                <span>{t("settings.gen.interfaceLanguage")}</span>
                <CustomSelect value={preference || lang} onChange={(e) => pickLanguage(e.target.value)}>
                  {languages.map((l) => (
                    <option key={l.code} value={l.code}>{l.name}{l.external ? " ★" : ""} ({l.code})</option>
                  ))}
                </CustomSelect>
              </label>
            </>
          )}

          {id === "theme" && (
            <>
              <h1>{t("wiz.theme.title")}</h1>
              <p className="muted">{t("wiz.theme.text")}</p>
              <div className="theme-grid">
                {BUILTIN_THEMES.map((b) => (
                  <button key={b} className={`theme-card ${settings.theme === b ? "on" : ""}`} onClick={() => onChange({ theme: b })}>
                    <Swatches c={BASE_COLORS[b]} />
                    <span>{t(`theme.${b}`)}</span>
                  </button>
                ))}
                {customThemes.map((c) => (
                  <button key={c.id} className={`theme-card ${settings.theme === `custom:${c.id}` ? "on" : ""}`} onClick={() => onChange({ theme: `custom:${c.id}` })}>
                    <Swatches c={c.colors} />
                    <span>{c.name}</span>
                  </button>
                ))}
              </div>
            </>
          )}

          {id === "account" && (
            <>
              <h1>{t("wiz.account.title")}</h1>
              <p className="muted">{t("wiz.account.text")}</p>
              {ms ? (
                <div className="notice wizard-ok">
                  <SkinHead account={ms} name={ms.username} size={44} />
                  <div>
                    <b>{t("wiz.account.signedAs", { name: ms.username })}</b>
                    <div className="muted small">{t("account.signedIn")} · Microsoft</div>
                  </div>
                  <Check size={20} className="accent" />
                </div>
              ) : (
                <>
                  {wait === "browser" && (
                    <div className="device">
                      <span className="spinner" />
                      <span className="muted">{t("account.browserWaiting")}</span>
                      <button className="ghost" onClick={cancel}>{t("common.cancel")}</button>
                    </div>
                  )}
                  {code && (
                    <div className="device">
                      <span className="muted">{t("account.deviceEnter")}</span>
                      <div className="device-code">{code.user_code}</div>
                      <button className="primary" onClick={() => api.openUrl(code.verification_uri)}>
                        {t("account.open", { host: code.verification_uri.replace("https://", "") })}
                      </button>
                      <span className="muted small"><span className="spinner sm" /> {t("account.deviceWaiting")}</span>
                      <button className="ghost" onClick={cancel}>{t("common.cancel")}</button>
                    </div>
                  )}
                  {!wait && (
                    <div className="login-methods">
                      <button className="primary" onClick={beginBrowser}>{t("account.loginBrowser")}</button>
                      <button className="ghost" onClick={beginDevice}>{t("account.loginDevice")}</button>
                      <small className="muted">{t("account.methodsHint")}</small>
                    </div>
                  )}
                  <small className="muted">{t("wiz.account.skipHint")}</small>
                </>
              )}
              {error && <div className="err">{error}</div>}
            </>
          )}

          {id === "storage" && (
            <>
              <h1>{t("wiz.storage.title")}</h1>
              <p className="muted">{t("wiz.storage.text")}</p>
              <div className="field">
                <span>{t("wiz.perf.dataDir")}</span>
                <div className="path-row">
                  <code>{dataDir || "…"}</code>
                  <button className="ghost sm" onClick={() => api.openDataDir("").catch(() => {})}><FolderOpen size={14} className="ic" />{t("settings.gen.openFolder")}</button>
                </div>
                <small className="muted">{t("wiz.perf.dataDirHint")}</small>
              </div>
              <div className="field">
                <span>{t("wiz.storage.instancesDir")}</span>
                <input value={instDir} spellCheck={false} placeholder="/home/…/instances" onChange={(e) => { setInstDir(e.target.value); setInstDirMsg(null); }} />
                <div className="btn-row">
                  <button className="primary sm" disabled={!instDir.trim()} onClick={applyInstDir}>{t("wiz.storage.apply")}</button>
                  {settings.instancesDir && <button className="ghost sm" onClick={resetInstDir}>{t("wiz.storage.useDefault")}</button>}
                </div>
                <small className="muted">{t("wiz.storage.hint")}</small>
                {instDirMsg && <small className={instDirMsg.ok ? "accent" : "bad-text"}>{instDirMsg.text}</small>}
              </div>
            </>
          )}

          {id === "perf" && (
            <>
              <h1>{t("wiz.perf.title")}</h1>
              <p className="muted">{t("wiz.perf.text")}</p>
              <div className="field">
                <span>RAM <b className="accent">{ram} GB</b></span>
                <input
                  type="range"
                  min={1}
                  max={maxRam}
                  step={1}
                  value={ram}
                  onChange={(e) => {
                    const v = Number(e.target.value);
                    onChange({ ramGb: v, ramMinGb: Math.min(settings.ramMinGb, v) });
                  }}
                />
                <div className="btn-row">
                  <small className="muted">{t("wiz.perf.recommended", { n: rec, total: totalRam })}</small>
                  {ram !== rec && <button className="ghost sm" onClick={() => onChange({ ramGb: rec, ramMinGb: Math.min(settings.ramMinGb, rec) })}>{t("wiz.perf.useRecommended")}</button>}
                </div>
              </div>
              <div className="field">
                <span>{t("settings.gen.channel")}</span>
                <div className="seg">
                  {CHANNELS.map((c) => (
                    <button key={c} className={settings.updateChannel === c ? "on" : ""} onClick={() => onChange({ updateChannel: c })}>
                      {t(`settings.gen.channel.${c}`)}
                    </button>
                  ))}
                </div>
                <small className="muted">{t(`settings.gen.channelDesc.${settings.updateChannel}`)}</small>
              </div>
            </>
          )}

          {id === "java" && (
            <>
              <h1>{t("wiz.java.title")}</h1>
              <p className="muted">{t("wiz.java.text")}</p>
              <div className="rt-list">
                {RUNTIMES.map((m) => (
                  <RuntimeRow key={m} major={m} installed={javas.find((j) => j.managed && j.major === m)} progress={javaProgress[m]} onInstall={() => onInstallJava(m)} onRemove={() => onRemoveJava(m)} />
                ))}
              </div>
              <div className="field">
                <span>{t("settings.java.detected")}</span>
                {javas.filter((j) => !j.managed).length === 0 && <small className="muted">{t("settings.java.none")}</small>}
                {javas.filter((j) => !j.managed).map((j) => (
                  <div key={j.path} className="sys-java"><b>Java {j.major}</b><small className="muted mono">{j.path}</small></div>
                ))}
              </div>
              <label className="field">
                <span>{t("settings.java.default")}</span>
                <CustomSelect value={javas.some((j) => j.path === settings.javaPath) ? settings.javaPath! : ""} onChange={(e) => onChange({ javaPath: e.target.value || null })}>
                  <option value="">{t("settings.java.auto")}</option>
                  {javas.map((j) => (
                    <option key={j.path} value={j.path}>Java {j.major} — {j.managed ? t("java.launcher") : t("java.system")}</option>
                  ))}
                </CustomSelect>
              </label>
              <small className="muted">{t("wiz.java.hint")}</small>
            </>
          )}

          {id === "summary" && (
            <>
              <h1>{t("wiz.summary.title")}</h1>
              <p className="muted">{t("wiz.summary.text")}</p>
              <dl className="facts">
                <dt>{t("settings.gen.interfaceLanguage")}</dt>
                <dd>{langName}</dd>
                <dt>{t("theme.title")}</dt>
                <dd>{themeName}</dd>
                <dt>{t("account.title")}</dt>
                <dd>{ms ? `${ms.username} (Microsoft)` : t("wiz.summary.noAccount")}</dd>
                <dt>{t("wiz.storage.instancesDir")}</dt>
                <dd className="mono">{settings.instancesDir || t("wiz.storage.default")}</dd>
                <dt>RAM</dt>
                <dd>{ram} GB</dd>
                <dt>Java</dt>
                <dd>{javas.find((j) => j.path === settings.javaPath) ? `Java ${javas.find((j) => j.path === settings.javaPath)!.major}` : t("settings.java.auto")}</dd>
                <dt>{t("settings.gen.channel")}</dt>
                <dd>{t(`settings.gen.channel.${settings.updateChannel}`)}</dd>
              </dl>
            </>
          )}
        </div>

        <div className="wizard-actions">
          <span className="spacer" />
          {step > 0 && (
            <button className="ghost" onClick={() => setStep(step - 1)}><ChevronLeft size={16} className="ic" />{t("wiz.back")}</button>
          )}
          {step < STEPS.length - 1 ? (
            <button className="primary" onClick={() => setStep(step + 1)}>
              {t("wiz.next")}<ChevronRight size={16} className="ic" />
            </button>
          ) : (
            <button className="primary" onClick={finish}>{t("wiz.finish")}</button>
          )}
        </div>
      </div>
    </div>
  );
}
