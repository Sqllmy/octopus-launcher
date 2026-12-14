import type { Settings } from "../api";
import { useTranslation } from "../i18n";

const ROWS: { key: keyof Settings; label: string }[] = [
  { key: "notifyLauncherUpdate", label: "notif.cat.launcherUpdate" },
  { key: "notifyModUpdates", label: "notif.cat.modUpdates" },
  { key: "notifyDownloads", label: "notif.cat.downloads" },
  { key: "notifyErrors", label: "notif.cat.errors" },
];

export default function NotificationSettings({ settings, onChange }: { settings: Settings; onChange: (p: Partial<Settings>) => void }) {
  const { t } = useTranslation();
  return (
    <>
      <section className="panel pad-lg">
        <h3>{t("notif.settingsTitle")}</h3>
        <p className="muted small">{t("notif.settingsHint")}</p>
        {ROWS.map((r) => (
          <label key={r.key} className="check">
            <input type="checkbox" checked={settings[r.key] as boolean} onChange={(e) => onChange({ [r.key]: e.target.checked })} />
            {t(r.label)}
          </label>
        ))}
      </section>
      <section className="panel pad-lg">
        <h3>{t("notif.system")}</h3>
        <label className="check">
          <input type="checkbox" checked={settings.systemNotifications} onChange={(e) => onChange({ systemNotifications: e.target.checked })} />
          {t("notif.systemToggle")}
        </label>
        <small className="muted">{t("notif.systemHint")}</small>
      </section>
    </>
  );
}
