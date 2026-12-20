import { useEffect, useRef, useState } from "react";
import { Download, FolderOpen, Pencil, Plus, Trash2, Upload } from "lucide-react";
import * as api from "../api";
import { useTranslation } from "../i18n";
import { applyTheme, BASE_COLORS, BUILTIN_THEMES, SPECIAL_THEMES, STANDARD_THEMES, COLOR_KEYS, isHex, parseTheme, slugify, themeJson, type BuiltinTheme, type ColorKey, type CustomTheme } from "../theme";
import CustomSelect from "./CustomSelect";

function Swatches({ c, id }: { c: CustomTheme["colors"]; id?: string }) {
  return (
    <span className="theme-sw" data-pv={id} style={{ background: c.bg, borderColor: c.border }}>
      <i style={{ background: c.panel, borderColor: c.border }} />
      <i style={{ background: c.accent }} />
      <b style={{ color: c.text }}>Aa</b>
    </span>
  );
}

/** Wybór motywu + kreator własnych motywów (podgląd na żywo, import/eksport .json). */
export default function ThemeSettings({
  theme,
  customs,
  onTheme,
  onReload,
}: {
  theme: string;
  customs: CustomTheme[];
  onTheme: (id: string) => void;
  onReload: () => void;
}) {
  const { t } = useTranslation();
  const [draft, setDraft] = useState<CustomTheme | null>(null);
  const [editingExisting, setEditingExisting] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const fileRef = useRef<HTMLInputElement>(null);

  // podgląd na żywo podczas edycji; po zamknięciu kreatora wraca zapisany motyw
  useEffect(() => {
    applyTheme(theme, customs, draft);
    return () => applyTheme(theme, customs, null);
  }, [draft, theme, customs]);

  const startNew = () => {
    setEditingExisting(false);
    setDraft({ id: "", name: "", base: "neutral", colors: { ...BASE_COLORS.neutral } });
  };

  const save = async () => {
    if (!draft) return;
    setError(null);
    try {
      const id = editingExisting ? draft.id : uniqueId(slugify(draft.name || "theme"));
      await api.saveTheme(id, themeJson({ ...draft, id, name: draft.name.trim() || id }));
      setDraft(null);
      onReload();
      onTheme(`custom:${id}`);
    } catch (e) {
      setError(String(e));
    }
  };

  const uniqueId = (base: string) => {
    let id = base;
    for (let n = 2; customs.some((c) => c.id === id); n++) id = `${base}-${n}`;
    return id;
  };

  const exportTheme = async (c: CustomTheme) => {
    setError(null);
    try {
      const path = await api.writeExport(`theme-${c.id}.json`, themeJson(c));
      setNote(t("theme.exported", { path }));
    } catch (e) {
      setError(String(e));
    }
  };

  const importTheme = async (f: File) => {
    setError(null);
    try {
      const id = uniqueId(slugify(f.name.replace(/\.json$/i, "")));
      const th = parseTheme(await f.text(), id);
      await api.saveTheme(id, themeJson(th));
      onReload();
      onTheme(`custom:${id}`);
      setNote(t("theme.imported", { name: th.name }));
    } catch (e) {
      setError(t("theme.importFailed") + ": " + String(e));
    }
  };

  const setColor = (k: ColorKey, v: string) => setDraft((d) => (d ? { ...d, colors: { ...d.colors, [k]: v } } : d));

  return (
    <section className="panel pad-lg">
      <h3>{t("theme.title")}</h3>
      <h4 className="theme-group">{t("theme.group.standard")}</h4>
      <div className="theme-grid">
        {STANDARD_THEMES.map((id) => (
          <button key={id} className={`theme-card ${theme === id ? "on" : ""}`} onClick={() => onTheme(id)}>
            <Swatches c={BASE_COLORS[id]} id={id} />
            <span>{t(`theme.${id}`)}</span>
          </button>
        ))}
        {customs.map((c) => (
          <div key={c.id} className={`theme-card custom ${theme === `custom:${c.id}` ? "on" : ""}`}>
            <button className="theme-pick" onClick={() => onTheme(`custom:${c.id}`)}>
              <Swatches c={c.colors} />
              <span>{c.name}</span>
            </button>
            <div className="theme-actions">
              <button title={t("theme.edit")} onClick={() => { setEditingExisting(true); setDraft({ ...c, colors: { ...c.colors } }); }}><Pencil size={14} /></button>
              <button title={t("theme.export")} onClick={() => exportTheme(c)}><Upload size={14} /></button>
              <button
                title={t("theme.delete")}
                onClick={() => {
                  if (!confirm(t("theme.confirmDelete", { name: c.name }))) return;
                  api.deleteTheme(c.id).then(() => {
                    if (theme === `custom:${c.id}`) onTheme("neutral");
                    onReload();
                  });
                }}
              >
                <Trash2 size={14} />
              </button>
            </div>
          </div>
        ))}
      </div>

      <h4 className="theme-group">{t("theme.group.special")}</h4>
      <div className="theme-grid">
        {SPECIAL_THEMES.map((id) => (
          <button key={id} className={`theme-card ${theme === id ? "on" : ""}`} onClick={() => onTheme(id)}>
            <Swatches c={BASE_COLORS[id]} id={id} />
            <span>{t(`theme.${id}`)}</span>
          </button>
        ))}
      </div>

      {!draft && (
        <div className="btn-row">
          <button className="ghost" onClick={startNew}><Plus size={15} className="ic" />{t("theme.create")}</button>
          <button className="ghost" onClick={() => fileRef.current?.click()}><Download size={15} className="ic" />{t("theme.import")}</button>
          <input ref={fileRef} type="file" accept=".json,application/json" hidden onChange={(e) => { const f = e.target.files?.[0]; e.target.value = ""; if (f) importTheme(f); }} />
          <button className="ghost" onClick={() => api.openDataDir("exports").catch(() => {})}><FolderOpen size={15} className="ic" />{t("theme.openExports")}</button>
        </div>
      )}
      {note && <small className="muted">{note}</small>}
      {error && <div className="err">{error}</div>}

      {draft && (
        <div className="theme-editor">
          <h3>{editingExisting ? t("theme.edit") : t("theme.create")}</h3>
          <div className="theme-top">
            <label className="field">
              <span>{t("theme.name")}</span>
              <input value={draft.name} maxLength={40} placeholder={t("theme.namePlaceholder")} onChange={(e) => setDraft({ ...draft, name: e.target.value })} />
            </label>
            <label className="field">
              <span>{t("theme.base")}</span>
              <CustomSelect
                value={draft.base}
                onChange={(e) => {
                  const base = e.target.value as BuiltinTheme;
                  setDraft({ ...draft, base, colors: { ...BASE_COLORS[base] } });
                }}
              >
                {BUILTIN_THEMES.map((b) => (
                  <option key={b} value={b}>{t(`theme.${b}`)}</option>
                ))}
              </CustomSelect>
            </label>
          </div>
          <div className="color-grid">
            {COLOR_KEYS.map((k) => (
              <div key={k} className="color-row">
                <span>{t(`theme.color.${k}`)}</span>
                <input type="color" value={isHex(draft.colors[k]) ? draft.colors[k] : "#000000"} onChange={(e) => setColor(k, e.target.value)} />
                <input className={`hex ${isHex(draft.colors[k]) ? "" : "invalid"}`} value={draft.colors[k]} maxLength={7} spellCheck={false} onChange={(e) => setColor(k, e.target.value.startsWith("#") ? e.target.value : `#${e.target.value}`)} />
              </div>
            ))}
          </div>
          <small className="muted">{t("theme.liveHint")}</small>
          <div className="actions">
            <button className="ghost" onClick={() => setDraft(null)}>{t("common.cancel")}</button>
            <button className="primary" disabled={COLOR_KEYS.some((k) => !isHex(draft.colors[k]))} onClick={save}>{t("common.save")}</button>
          </div>
        </div>
      )}
    </section>
  );
}
