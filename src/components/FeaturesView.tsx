import { useState } from "react";
import { Cpu, RefreshCw, RotateCcw, Wand2 } from "lucide-react";
import * as api from "../api";
import type { HardwareAnalysis, Settings } from "../api";
import { useTranslation } from "../i18n";
import { SPECIAL_THEMES, type BuiltinTheme } from "../theme";
import { useToast } from "./mediaCommon";

type Props = { settings: Settings; onChange: (p: Partial<Settings>) => void };

function Row({ title, hint, on, onToggle, badge, locked }: { title: string; hint: string; on: boolean; onToggle: () => void; badge?: string; locked?: boolean }) {
  return (
    <div className="exp-row">
      <span>
        <b>{title}{badge && <span className="badge beta">{badge}</span>}</b>
        <small className="muted">{hint}</small>
      </span>
      <button type="button" role="switch" aria-checked={on} aria-label={title} disabled={locked} className={`switch ${on ? "on" : ""} ${locked ? "locked" : ""}`} onClick={onToggle} />
    </div>
  );
}

/** Eksperymentalna analiza PC → nienarzucone zalecenie globalnych ustawień gry. */
function PcAnalysis({ settings, onChange }: Props) {
  const { t } = useTranslation();
  const toast = useToast();
  const [data, setData] = useState<HardwareAnalysis | null>(null);
  const [busy, setBusy] = useState(false);

  const run = async () => {
    setBusy(true);
    try {
      setData(await api.analyzeHardware());
    } catch (e) {
      toast.show(String(e), true);
    } finally {
      setBusy(false);
    }
  };

  // wypełnia pola globalnych ustawień gry (nie włącza „stosuj przy starcie” ani nie zapisuje options.txt)
  const fill = () => {
    if (!data) return;
    const r = data.recommendation;
    onChange({ globalGame: { ...settings.globalGame, renderDistance: r.renderDistance, fov: r.fov, maxFps: r.maxFps, soundMaster: r.soundMaster, soundMusic: r.soundMusic, guiScale: r.guiScale } });
    toast.show(t("pc.filled"));
  };

  const hw = data?.hardware;
  const rec = data?.recommendation;
  return (
    <div className="pc-analysis">
      <div className="exp-row">
        <span>
          <b>{t("pc.title")}<span className="badge beta">BETA</span></b>
          <small className="muted">{t("pc.hint")}</small>
        </span>
        <button className="ghost" disabled={busy} onClick={() => void run()}>
          {busy ? <span className="spinner sm" /> : data ? <RefreshCw size={14} className="ic" /> : <Cpu size={14} className="ic" />}
          {data ? t("pc.rerun") : t("pc.run")}
        </button>
      </div>
      {hw && rec && (
        <div className="pc-result">
          <dl className="facts">
            <dt>CPU</dt>
            <dd>{hw.cpuName} · {t("pc.cores", { n: hw.cpuCores })}</dd>
            <dt>RAM</dt>
            <dd>{hw.ramGb} GB</dd>
            <dt>GPU</dt>
            <dd>{hw.gpuName ?? t("pc.unknown")}{hw.gpuName && hw.gpuIntegrated ? ` (${t("pc.integrated")})` : ""}</dd>
            <dt>VRAM</dt>
            <dd>{hw.vramMb ? `${(hw.vramMb / 1024).toFixed(hw.vramMb % 1024 ? 1 : 0)} GB` : t("pc.unknown")}</dd>
          </dl>
          <p className="small">
            <b>{t(`pc.tier.${rec.tier}`)}</b> — {t("pc.suggest", { rd: rec.renderDistance, fov: rec.fov, fps: rec.maxFps, vol: rec.soundMaster, music: rec.soundMusic })}
          </p>
          <div className="btn-row">
            <button className="primary" onClick={fill}><Wand2 size={14} className="ic" />{t("pc.fill")}</button>
            <button className="ghost" onClick={() => window.dispatchEvent(new CustomEvent("octopus:nav", { detail: "settings:game" }))}>{t("pc.openGame")}</button>
          </div>
          <small className="muted">{t("pc.note")}</small>
        </div>
      )}
      {toast.node}
    </div>
  );
}

/** Sekcja „Funkcje” w Ustawieniach: widoczność elementów launchera, funkcje eksperymentalne i ponowna konfiguracja. */
export function FeaturesPanels({ settings, onChange }: Props) {
  const { t } = useTranslation();
  const special = (SPECIAL_THEMES as BuiltinTheme[]).map((id) => t(`theme.${id}`)).join(", ");
  return (
    <>
      <section className="panel pad-lg">
        <h3>{t("features.interface")}</h3>
        <Row title={t("features.changelogs")} hint={t("features.changelogsHint")} badge={t("features.soon")} on={false} locked onToggle={() => {}} />
        <Row title={t("features.support")} hint={t("features.supportHint")} badge="TEST" on={settings.showSupportButtons} onToggle={() => onChange({ showSupportButtons: !settings.showSupportButtons })} />
        <Row title={t("features.animations")} hint={t("features.animationsHint", { themes: special })} on={settings.animatedBackgrounds} onToggle={() => onChange({ animatedBackgrounds: !settings.animatedBackgrounds })} />
      </section>

      <section className="panel pad-lg">
        <h3>{t("settings.exp.title")}</h3>
        <div className="notice warn small">{t("settings.exp.warning")}</div>
        <Row title={t("settings.exp.legacyInstaller")} hint={t("settings.exp.legacyInstallerHint")} on={settings.experimentalLegacyInstaller} onToggle={() => onChange({ experimentalLegacyInstaller: !settings.experimentalLegacyInstaller })} />
        <Row title={t("settings.exp.octoExport")} hint={t("settings.exp.octoExportHint")} on={settings.experimentalOctoExport} onToggle={() => onChange({ experimentalOctoExport: !settings.experimentalOctoExport })} />
        <Row title={t("settings.exp.packGrouping")} hint={t("settings.exp.packGroupingHint")} on={settings.experimentalPackGrouping} onToggle={() => onChange({ experimentalPackGrouping: !settings.experimentalPackGrouping })} />
        <Row title={t("features.friends")} hint={t("features.friendsHint")} badge="ALPHA" on={settings.experimentalFriends} onToggle={() => onChange({ experimentalFriends: !settings.experimentalFriends })} />
        <PcAnalysis settings={settings} onChange={onChange} />
      </section>

      <section className="panel pad-lg">
        <h3>{t("settings.gen.onboarding")}</h3>
        <small className="muted">{t("settings.gen.onboardingHint")}</small>
        <div className="btn-row">
          <button className="ghost" onClick={() => onChange({ setupCompleted: false })}><RotateCcw size={14} className="ic" />{t("settings.gen.onboardingBtn")}</button>
        </div>
      </section>

      <p className="muted small features-note">{t("features.intro")}</p>
    </>
  );
}
