import { useState } from "react";
import { PackageCheck } from "lucide-react";
import * as api from "../api";
import type { JavaBundleItem, JavaInstall, JavaProgress } from "../api";
import { useTranslation } from "../i18n";

export const BUNDLE_VERSIONS = [8, 16, 17, 21, 25];

/** Instalacja całego pakietu Java 8/16/17/21/25 jedną akcją, ze statusem każdej wersji i wynikiem rollbacku. */
export default function RuntimeBundle({ javas, progress }: { javas: JavaInstall[]; progress: Record<number, JavaProgress> }) {
  const { t } = useTranslation();
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<JavaBundleItem[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const missing = BUNDLE_VERSIONS.filter((m) => !javas.some((j) => j.managed && j.major === m));

  const run = async () => {
    setBusy(true);
    setError(null);
    setResult(null);
    try {
      setResult(await api.installJavaBundle());
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const state = (m: number): string => {
    const r = result?.find((x) => x.major === m);
    if (r) return t(`java.bundle.st.${r.status}`);
    const p = progress[m];
    if (p?.stage === "download" || p?.stage === "extract") return `${t(p.stage === "download" ? "settings.java.downloading" : "settings.java.extracting")} ${p.total ? Math.round((p.done / p.total) * 100) + "%" : "…"}`;
    return javas.some((j) => j.managed && j.major === m) ? t("java.bundle.st.installed") : t("java.bundle.st.missing");
  };

  const failed = result?.find((r) => r.status === "failed");
  return (
    <div className="rt-bundle">
      <div className="rt-bundle-head">
        <div>
          <b>{t("java.bundle.title")}</b>
          <small className="muted">{t("java.bundle.hint")}</small>
        </div>
        <button className="primary" disabled={busy || missing.length === 0} onClick={run}>
          <PackageCheck size={15} className="ic" />
          {missing.length === 0 ? t("java.bundle.complete") : busy ? t("java.bundle.busy") : t("java.bundle.install", { n: missing.length })}
        </button>
      </div>
      <ul className="rt-bundle-list">
        {BUNDLE_VERSIONS.map((m) => (
          <li key={m} className={result?.find((x) => x.major === m)?.status ?? ""}>
            <b>Java {m}</b>
            <span className="muted small">{state(m)}</span>
          </li>
        ))}
      </ul>
      {failed && <p className="notice err">{t("java.bundle.failed", { major: failed.major, error: failed.error ?? "" })}</p>}
      {error && <p className="notice err">{error}</p>}
    </div>
  );
}
