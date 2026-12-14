import { useRef, useState } from "react";
import { Download, FolderOpen, RefreshCw, Upload } from "lucide-react";
import * as api from "../api";
import { useTranslation } from "../i18n";
import { exportTemplateCsv, parseTranslation, toCsv, type ParsedTranslation } from "../translations";

/** Eksport szablonu tłumaczenia (JSON/CSV) i import gotowego tłumaczenia społeczności. */
export default function LocaleTools() {
  const { t, reload } = useTranslation();
  const [note, setNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [parsed, setParsed] = useState<ParsedTranslation | null>(null);
  const fileRef = useRef<HTMLInputElement>(null);

  const doExport = async () => {
    setError(null);
    try {
      const path = await api.writeExport("octopus-translation-template.csv", exportTemplateCsv());
      setNote(t("locale.exported", { path }));
    } catch (e) {
      setError(String(e));
    }
  };

  const doReload = async () => {
    setError(null);
    try {
      await api.syncLocales();
      const n = await reload();
      setNote(t("locale.reloaded", { n }));
    } catch (e) {
      setError(String(e));
    }
  };

  const doParse = async (f: File) => {
    setError(null);
    setNote(null);
    try {
      setParsed(parseTranslation(await f.text(), f.name));
    } catch (e) {
      setParsed(null);
      setError(t("locale.importFailed") + ": " + String(e));
    }
  };

  const doSave = async () => {
    if (!parsed) return;
    setError(null);
    const code = parsed.code.trim();
    if (!/^[a-z0-9_-]{2,12}$/.test(code)) return setError(t("locale.badCode"));
    try {
      const dict = { ...parsed.dict, _name: parsed.name.trim() || code };
      await api.saveLocale(code, toCsv(dict, ["_name", ...Object.keys(dict).filter((k) => k !== "_name")]));
      await reload();
      setNote(t("locale.saved", { name: dict._name, code }));
      setParsed(null);
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <div className="locale-tools">
      <div className="field">
        <span>{t("locale.exportTitle")}</span>
        <div className="btn-row">
          <button className="ghost" onClick={() => api.openDataDir("locales").catch(() => {})}><FolderOpen size={15} className="ic" />{t("locale.openFolder")}</button>
          <button className="ghost" onClick={doExport}><Upload size={15} className="ic" />{t("locale.exportTemplate")}</button>
          <button className="ghost" onClick={doReload}><RefreshCw size={15} className="ic" />{t("locale.reload")}</button>
          <button className="ghost" onClick={() => fileRef.current?.click()}><Download size={15} className="ic" />{t("locale.import")}</button>
          <input ref={fileRef} type="file" accept=".json,.csv,application/json,text/csv" hidden onChange={(e) => { const f = e.target.files?.[0]; e.target.value = ""; if (f) doParse(f); }} />
        </div>
        <small className="muted">{t("locale.hint")}</small>
      </div>

      {parsed && (
        <div className="theme-editor">
          <div className="theme-top">
            <label className="field">
              <span>{t("locale.code")}</span>
              <input value={parsed.code} maxLength={12} spellCheck={false} onChange={(e) => setParsed({ ...parsed, code: e.target.value.toLowerCase() })} />
            </label>
            <label className="field">
              <span>{t("locale.name")}</span>
              <input value={parsed.name} maxLength={40} onChange={(e) => setParsed({ ...parsed, name: e.target.value })} />
            </label>
          </div>
          <small className="muted">{t("locale.stats", { done: parsed.translated, total: parsed.total })}</small>
          {parsed.unknown.length > 0 && <small className="bad-text">{t("locale.unknown", { n: parsed.unknown.length })}</small>}
          <div className="actions">
            <button className="ghost" onClick={() => setParsed(null)}>{t("common.cancel")}</button>
            <button className="primary" onClick={doSave}>{t("locale.save")}</button>
          </div>
        </div>
      )}
      {note && <small className="muted">{note}</small>}
      {error && <div className="err">{error}</div>}
    </div>
  );
}
