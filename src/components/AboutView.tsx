import { useEffect, useState } from "react";
import * as api from "../api";
import type { AppInfo, Settings } from "../api";
import { useTranslation } from "../i18n";
import AboutPanel from "./AboutPanel";
import type { UpdateState } from "./UpdatesPanel";

/** Samodzielny widok „About” (pozycja w sidebarze). */
export default function AboutView({ settings, update }: { settings: Settings; update: UpdateState }) {
  const { t } = useTranslation();
  const [info, setInfo] = useState<AppInfo | null>(null);
  useEffect(() => {
    api.appInfo().then(setInfo).catch(() => {});
  }, []);
  return (
    <div className="page">
      <div className="section-head">
        <h1>{t("about.title")}</h1>
      </div>
      <AboutPanel info={info} settings={settings} u={update} />
    </div>
  );
}
