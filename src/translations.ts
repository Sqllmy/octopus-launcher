/** Tłumaczenia jako CSV `key,value` (UTF-8) – parser, serializacja i szablon eksportu. */

const RAW = import.meta.glob("./locales/*.csv", { query: "?raw", import: "default", eager: true }) as Record<string, string>;

/** Parser CSV (RFC 4180): cudzysłowy, podwojone cudzysłowy, przecinki i nowe linie w komórkach. */
export function parseCsv(text: string, delim = ","): string[][] {
  const t = text.replace(/^﻿/, "");
  const rows: string[][] = [];
  let row: string[] = [];
  let cell = "";
  let q = false;
  for (let i = 0; i < t.length; i++) {
    const c = t[i];
    if (q) {
      if (c === '"') {
        if (t[i + 1] === '"') (cell += '"'), i++;
        else q = false;
      } else cell += c;
    } else if (c === '"') q = true;
    else if (c === delim) (row.push(cell), (cell = ""));
    else if (c === "\n" || c === "\r") {
      if (c === "\r" && t[i + 1] === "\n") i++;
      row.push(cell);
      cell = "";
      if (row.some((x) => x !== "")) rows.push(row);
      row = [];
    } else cell += c;
  }
  row.push(cell);
  if (row.some((x) => x !== "")) rows.push(row);
  return rows;
}

export type Dict = Record<string, string>;

/** Słownik z pliku `key,value` (pomija nagłówek i puste wartości). */
export function parseLocaleCsv(text: string): Dict {
  const out: Dict = {};
  for (const r of parseCsv(text)) {
    const k = (r[0] ?? "").trim();
    const v = r[1] ?? "";
    if (k && k !== "key" && v.trim() !== "") out[k] = v;
  }
  return out;
}

function flatten(o: unknown, prefix = "", out: Dict = {}): Dict {
  if (o && typeof o === "object" && !Array.isArray(o)) {
    for (const [k, v] of Object.entries(o as Record<string, unknown>)) {
      if (typeof v === "string") out[prefix + k] = v;
      else if (v && typeof v === "object") flatten(v, `${prefix}${k}.`, out);
    }
  }
  return out;
}

/** Plik z dysku (csv lub json) → słownik. */
export function parseLocaleFile(content: string, format: string): Dict {
  return format === "json" ? flatten(JSON.parse(content.replace(/^﻿/, ""))) : parseLocaleCsv(content);
}

const cell = (v: string) => (/[",\n\r]/.test(v) ? `"${v.replace(/"/g, '""')}"` : v);
export const toCsv = (d: Dict, keys: string[]): string =>
  ["key,value", ...keys.map((k) => `${cell(k)},${cell(d[k] ?? "")}`)].join("\n") + "\n";

/** Wbudowane języki (`src/locales/<kod>.csv`). */
export const BUILTIN: Record<string, Dict> = Object.fromEntries(
  Object.entries(RAW).map(([path, text]) => [path.replace(/^.*\/(.+)\.csv$/, "$1"), parseLocaleCsv(text)]),
);

const EN = BUILTIN.en ?? {};
export const translationKeys = () => Object.keys(EN);

/** Szablon do tłumaczenia: klucze + angielskie wartości, `_name` do uzupełnienia. */
export function exportTemplateCsv(): string {
  return "﻿" + toCsv({ ...EN, _name: "" }, translationKeys());
}

export interface ParsedTranslation {
  code: string;
  name: string;
  dict: Dict;
  translated: number;
  total: number;
  unknown: string[];
}

export function parseTranslation(text: string, filename: string): ParsedTranslation {
  const flat = parseLocaleFile(text, /\.json$/i.test(filename) ? "json" : "csv");
  const known = new Set(Object.keys(EN));
  const unknown = Object.keys(flat).filter((k) => !known.has(k));
  const dict: Dict = { ...EN };
  let translated = 0;
  for (const k of translationKeys()) {
    const v = flat[k];
    if (typeof v === "string" && v.trim() !== "") {
      dict[k] = v;
      if (v !== EN[k] && k !== "_name") translated++;
    }
  }
  const code = filename.replace(/\.[^.]+$/, "").toLowerCase().replace(/[^a-z0-9_-]/g, "").slice(0, 12);
  const name = (flat._name ?? "").trim() || code;
  dict._name = name;
  return { code, name, dict, translated, total: translationKeys().length - 1, unknown };
}
