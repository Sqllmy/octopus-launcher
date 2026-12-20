import { useState } from "react";
import * as api from "../api";
import type { GlobalGame, Settings } from "../api";
import { useTranslation } from "../i18n";
import { useToast } from "./mediaCommon";

type NumKey = "renderDistance" | "fov" | "soundMaster" | "soundMusic" | "maxFps" | "guiScale";

const FIELDS: { key: NumKey; min: number; max: number; step: number; def: number; unit?: string }[] = [
  { key: "renderDistance", min: 2, max: 32, step: 1, def: 12, unit: "ch" },
  { key: "fov", min: 30, max: 110, step: 1, def: 70, unit: "°" },
  { key: "soundMaster", min: 0, max: 100, step: 1, def: 100, unit: "%" },
  { key: "soundMusic", min: 0, max: 100, step: 1, def: 100, unit: "%" },
  { key: "maxFps", min: 10, max: 260, step: 5, def: 120 },
  { key: "guiScale", min: 0, max: 4, step: 1, def: 0 },
];

/** Globalne ustawienia gry: zmieniają wyłącznie wybrane klucze `options.txt`. */
export default function GlobalGameSettings({ settings, onChange }: { settings: Settings; onChange: (p: Partial<Settings>) => void }) {
  const { t } = useTranslation();
  const toast = useToast();
  const [busy, setBusy] = useState(false);
  const g = settings.globalGame;
  const set = (p: Partial<GlobalGame>) => onChange({ globalGame: { ...g, ...p } });

  const apply = async () => {
    setBusy(true);
    try {
      const n = await api.applyGlobalGame(settings, null);
      toast.show(t("game.applied", { n }));
    } catch (e) {
      toast.show(String(e), true);
    } finally {
      setBusy(false);
    }
  };

  const valueLabel = (k: NumKey, v: number, unit?: string) => {
    if (k === "guiScale" && v === 0) return t("game.auto");
    if (k === "maxFps" && v >= 260) return t("game.unlimited");
    return `${v}${unit ? ` ${unit}` : ""}`;
  };

  return (
    <section className="panel pad-lg">
      <h3>{t("game.title")}</h3>
      <p className="muted small">{t("game.hint")}</p>
      <div className="exp-row">
        <span>
          <b>{t("game.applyOnLaunch")}</b>
          <small className="muted">{t("game.applyOnLaunchHint")}</small>
        </span>
        <button type="button" role="switch" aria-checked={g.applyOnLaunch} aria-label={t("game.applyOnLaunch")} className={`switch ${g.applyOnLaunch ? "on" : ""}`} onClick={() => set({ applyOnLaunch: !g.applyOnLaunch })} />
      </div>
      <div className="game-grid">
        {FIELDS.map((f) => {
          const v = g[f.key];
          return (
            <div className="field game-field" key={f.key}>
              <label className="check">
                <input type="checkbox" checked={v != null} onChange={(e) => set({ [f.key]: e.target.checked ? f.def : null } as Partial<GlobalGame>)} />
                <span>{t(`game.${f.key}`)}</span>
                {v != null && <b className="accent">{valueLabel(f.key, v, f.unit)}</b>}
              </label>
              {v != null && <input type="range" min={f.min} max={f.max} step={f.step} value={v} onChange={(e) => set({ [f.key]: Number(e.target.value) } as Partial<GlobalGame>)} />}
            </div>
          );
        })}
        <div className="field game-field">
          <label className="check">
            <input type="checkbox" checked={g.fullscreen != null} onChange={(e) => set({ fullscreen: e.target.checked ? false : null })} />
            <span>{t("game.fullscreen")}</span>
          </label>
          {g.fullscreen != null && (
            <div className="seg">
              {[false, true].map((v) => (
                <button key={String(v)} className={g.fullscreen === v ? "on" : ""} onClick={() => set({ fullscreen: v })}>{t(v ? "game.on" : "game.off")}</button>
              ))}
            </div>
          )}
        </div>
      </div>
      <div className="btn-row">
        <button className="primary" disabled={busy} onClick={apply}>{t("game.apply")}</button>
      </div>
      <small className="muted">{t("game.fovNote")}</small>
      {toast.node}
    </section>
  );
}
