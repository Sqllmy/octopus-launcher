import { useEffect, useState } from "react";
import type { Instance } from "../api";
import { useTranslation } from "../i18n";
import CustomSelect from "./CustomSelect";
import LogsPanel from "./LogsPanel";
import ScreenshotsPanel from "./ScreenshotsPanel";

/** Widok globalny: zrzuty ekranu i logi ze wszystkich profili z filtrem profilu. */
export type MediaPreset = { instanceId: string; tab: "screenshots" | "logs"; n: number };

export default function MediaView({ instances, preset }: { instances: Instance[]; preset?: MediaPreset | null }) {
  const { t } = useTranslation();
  const [tab, setTab] = useState<"screenshots" | "logs">("screenshots");
  const [instanceId, setInstanceId] = useState("");
  useEffect(() => {
    if (!preset) return;
    setTab(preset.tab);
    setInstanceId(preset.instanceId);
  }, [preset]);
  const id = instanceId && instances.some((i) => i.id === instanceId) ? instanceId : null;
  return (
    <div className="page media-page">
      <div className="section-head">
        <div>
          <h1>{t("media.title")}</h1>
          <span className="muted">{t("media.subtitle")}</span>
        </div>
        <div className="btn-row">
          <div className="seg">
            <button className={tab === "screenshots" ? "on" : ""} onClick={() => setTab("screenshots")}>{t("media.tab.screenshots")}</button>
            <button className={tab === "logs" ? "on" : ""} onClick={() => setTab("logs")}>{t("media.tab.logs")}</button>
          </div>
          <CustomSelect value={id ?? ""} onChange={(e) => setInstanceId(e.target.value)} aria-label={t("media.instance")}>
            <option value="">{t("media.allInstances")}</option>
            {instances.map((i) => (
              <option key={i.id} value={i.id}>{i.name}</option>
            ))}
          </CustomSelect>
        </div>
      </div>
      {tab === "screenshots" ? <ScreenshotsPanel key={id ?? "all"} instanceId={id} /> : <LogsPanel key={id ?? "all"} instanceId={id} />}
    </div>
  );
}
