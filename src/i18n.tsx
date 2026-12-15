import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { BUILTIN, parseLocaleFile, type Dict } from "./translations";

export interface LanguageInfo {
  code: string;
  name: string;
  external: boolean;
}

const FALLBACK = "en";
const STORAGE_KEY = "octopus.lang";


interface Ctx {
  /** Aktualny kod języka (po rozwiązaniu „auto”). */
  lang: string;
  /** Preferencja: kod albo "" (automatycznie). */
  preference: string;
  languages: LanguageInfo[];
  setLanguage: (code: string) => void;
  /** Wczytuje ponownie pliki `custom/locales/*` z dysku; zwraca liczbę języków. */
  reload: () => Promise<number>;
  t: (key: string, vars?: Record<string, string | number>) => string;
}

const I18nContext = createContext<Ctx | null>(null);

function detect(codes: string[]): string {
  const nav = (navigator.language || "en").toLowerCase();
  return codes.find((c) => c.toLowerCase() === nav) ?? codes.find((c) => nav.startsWith(c.toLowerCase())) ?? FALLBACK;
}

let currentT: (key: string, vars?: Record<string, string | number>) => string = (k) => k;
/** Tłumaczenie poza komponentami Reacta (np. okno potwierdzenia w warstwie API). */
export const i18nText = (key: string, vars?: Record<string, string | number>) => currentT(key, vars);

export function I18nProvider({ children }: { children: ReactNode }) {
  const [external, setExternal] = useState<Record<string, Dict>>({});
  const [preference, setPreference] = useState(() => localStorage.getItem(STORAGE_KEY) ?? "");

  const reload = useCallback(async () => {
    try {
      const files = await invoke<{ code: string; content: string; format: string }[]>("list_locales");
      const next: Record<string, Dict> = {};
      for (const f of files) {
        try {
          const d = parseLocaleFile(f.content, f.format);
          if (Object.keys(d).length) next[f.code] = d;
        } catch {
          /* uszkodzony plik – pomijamy */
        }
      }
      setExternal(next);
      return new Set([...Object.keys(BUILTIN), ...Object.keys(next)]).size;
    } catch {
      return Object.keys(BUILTIN).length;
    }
  }, []);
  useEffect(() => void reload(), [reload]);

  const dicts = useMemo(() => {
    const out: Record<string, Dict> = {};
    for (const c of new Set([...Object.keys(BUILTIN), ...Object.keys(external)])) {
      out[c] = { ...(BUILTIN[c] ?? {}), ...(external[c] ?? {}) };
    }
    return out;
  }, [external]);

  const languages = useMemo<LanguageInfo[]>(
    () =>
      Object.keys(dicts)
        .sort()
        .map((code) => ({ code, name: dicts[code]["_name"] ?? code, external: !(code in BUILTIN) })),
    [dicts, external],
  );

  const lang = dicts[preference] ? preference : detect(Object.keys(dicts));

  const setLanguage = useCallback((code: string) => {
    setPreference(code);
    localStorage.setItem(STORAGE_KEY, code);
  }, []);

  const t = useCallback(
    (key: string, vars?: Record<string, string | number>) => {
      let s = dicts[lang]?.[key] ?? dicts[FALLBACK]?.[key] ?? key;
      if (vars) for (const [k, v] of Object.entries(vars)) s = s.split(`{${k}}`).join(String(v));
      return s;
    },
    [dicts, lang],
  );

  useEffect(() => {
    currentT = t;
  }, [t]);

  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);

  const value = useMemo(
    () => ({ lang, preference, languages, setLanguage, reload, t }),
    [lang, preference, languages, setLanguage, reload, t],
  );
  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export function useTranslation(): Ctx {
  const ctx = useContext(I18nContext);
  if (!ctx) throw new Error("useTranslation poza I18nProvider");
  return ctx;
}
