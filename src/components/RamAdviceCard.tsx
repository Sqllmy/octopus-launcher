import { useEffect, useState } from "react";
import * as api from "../api";
import type { RamAdvice } from "../api";
import { useTranslation } from "../i18n";

/** Informacyjne zalecenie RAM (nie narzuca wartości). */
export default function RamAdviceCard({ instanceId, current, refreshKey }: { instanceId: string; current: number; refreshKey?: number }) {
  const { t } = useTranslation();
  const [a, setA] = useState<RamAdvice | null>(null);
  useEffect(() => {
    let off = false;
    api.ramAdvice(instanceId).then((r) => !off && setA(r)).catch(() => !off && setA(null));
    return () => {
      off = true;
    };
  }, [instanceId, refreshKey]);
  if (!a) return null;
  const range = a.recMinGb === a.recMaxGb ? `${a.recMinGb} GB` : `${a.recMinGb}–${a.recMaxGb} GB`;
  const state = current < a.minGb ? "low" : current < a.recMinGb ? "below" : current > a.recMaxGb + 2 ? "high" : "ok";
  return (
    <div className={`ram-advice ${state}`}>
      <b>{t("ram.title")}: {range}</b>
      <small className="muted">{t(`ram.tier.${a.tier}`, { mods: a.mods })}{a.shaders ? ` · ${t("ram.shaders")}` : ""} · {t("ram.min", { min: a.minGb })}</small>
      {state === "low" && <small className="bad-text">{t("ram.low", { min: a.minGb })}</small>}
      {state === "below" && <small className="warn-text">{t("ram.below")}</small>}
      {(state === "high" || (a.warnAboveGb != null && current > a.warnAboveGb)) && <small className="warn-text">{t("ram.gc", { gb: a.warnAboveGb ?? 12 })}</small>}
      {a.capped && <small className="muted">{t("ram.capped", { sys: a.systemGb })}</small>}
    </div>
  );
}
