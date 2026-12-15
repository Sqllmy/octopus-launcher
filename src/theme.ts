export type BuiltinTheme = "dark" | "neutral" | "light" | "warm";
export const BUILTIN_THEMES: BuiltinTheme[] = ["dark", "neutral", "light", "warm"];

export const COLOR_KEYS = ["bg", "panel", "sidebar", "border", "accent", "text", "muted"] as const;
export type ColorKey = (typeof COLOR_KEYS)[number];
export type Colors = Record<ColorKey, string>;

export interface CustomTheme {
  id: string;
  name: string;
  base: BuiltinTheme;
  colors: Colors;
}

/** Kolory wbudowanych motywów (lustro zmiennych z styles.css) – baza dla edytora i podglądów. */
export const BASE_COLORS: Record<BuiltinTheme, Colors> = {
  dark: { bg: "#0b0c0e", panel: "#131416", sidebar: "#131416", border: "#26272b", accent: "#e12525", text: "#eceeef", muted: "#8d9094" },
  neutral: { bg: "#232323", panel: "#2d2d2d", sidebar: "#2d2d2d", border: "#474747", accent: "#e12525", text: "#ececec", muted: "#9a9a9a" },
  warm: { bg: "#e8e5de", panel: "#f3f1eb", sidebar: "#f3f1eb", border: "#d5d0c5", accent: "#c62828", text: "#1f1e1b", muted: "#6f6b61" },
  light: { bg: "#efefef", panel: "#fafafa", sidebar: "#ffffff", border: "#d4d4d4", accent: "#d92020", text: "#1a1a1a", muted: "#6b6b6b" },
};

const VAR: Record<ColorKey, string> = { bg: "--bg", panel: "--panel", sidebar: "--sidebar", border: "--border", accent: "--accent", text: "--text", muted: "--muted" };
const DERIVED = ["--hover", "--text-2", "--muted-2", "--bg-deep", "--titlebar", "--accent-glow", "--accent-soft", "--accent-2"];
const CACHE = "octopus.theme";

export const isHex = (v: string) => /^#[0-9a-fA-F]{6}$/.test(v);

function luminance(hex: string) {
  const n = parseInt(hex.slice(1), 16);
  const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((c) => {
    const x = c / 255;
    return x <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function customVars(c: Colors): Record<string, string> {
  const v: Record<string, string> = {};
  for (const k of COLOR_KEYS) v[VAR[k]] = c[k];
  v["--hover"] = "color-mix(in srgb, var(--panel) 88%, var(--text) 12%)";
  v["--text-2"] = "color-mix(in srgb, var(--text) 88%, var(--bg))";
  v["--muted-2"] = "color-mix(in srgb, var(--muted) 70%, var(--text))";
  v["--bg-deep"] = "color-mix(in srgb, var(--bg) 82%, #000)";
  v["--titlebar"] = "color-mix(in srgb, var(--bg) 90%, #000)";
  v["--accent-glow"] = "color-mix(in srgb, var(--accent) 45%, transparent)";
  v["--accent-soft"] = "color-mix(in srgb, var(--accent) 9%, transparent)";
  v["--accent-2"] = "color-mix(in srgb, var(--accent) 88%, #000)";
  return v;
}

function setTheme(base: BuiltinTheme, vars: Record<string, string>, scheme?: string) {
  const el = document.documentElement;
  el.dataset.theme = base;
  for (const n of [...Object.values(VAR), ...DERIVED]) el.style.removeProperty(n);
  for (const [k, val] of Object.entries(vars)) el.style.setProperty(k, val);
  el.style.colorScheme = scheme ?? (base === "light" || base === "warm" ? "light" : "dark");
}

/** Stosuje motyw: "dark" | "neutral" | "light" | "warm" | "custom:<id>" (lub podgląd roboczy `draft`). */
export function applyTheme(pref: string, customs: CustomTheme[], draft?: CustomTheme | null) {
  const custom = draft ?? (pref.startsWith("custom:") ? customs.find((c) => c.id === pref.slice(7)) : undefined);
  let base: BuiltinTheme, vars: Record<string, string>, scheme: string | undefined;
  if (custom) {
    base = custom.base;
    vars = customVars(custom.colors);
    scheme = luminance(custom.colors.bg) > 0.4 ? "light" : "dark";
  } else {
    base = (BUILTIN_THEMES as string[]).includes(pref) ? (pref as BuiltinTheme) : "dark";
    vars = {};
  }
  setTheme(base, vars, scheme);
  if (!draft) {
    try {
      localStorage.setItem(CACHE, JSON.stringify({ base, vars, scheme }));
    } catch {
      /* brak localStorage */
    }
  }
}

/** Natychmiastowe przywrócenie ostatniego motywu przy starcie (bez mignięcia). */
export function applySaved() {
  try {
    const c = JSON.parse(localStorage.getItem(CACHE) ?? "null");
    if (c?.base) setTheme(c.base, c.vars ?? {}, c.scheme);
  } catch {
    /* ignoruj */
  }
}

export function parseTheme(text: string, fallbackId: string): CustomTheme {
  const d = JSON.parse(text);
  if (!d || typeof d !== "object") throw new Error("Invalid theme file");
  const base: BuiltinTheme = (BUILTIN_THEMES as string[]).includes(d.base) ? d.base : "dark";
  const colors = { ...BASE_COLORS[base] };
  for (const k of COLOR_KEYS) if (typeof d.colors?.[k] === "string" && isHex(d.colors[k])) colors[k] = d.colors[k];
  return { id: fallbackId, name: String(d.name ?? fallbackId).slice(0, 40) || fallbackId, base, colors };
}

export const themeJson = (t: CustomTheme) => JSON.stringify({ name: t.name, base: t.base, colors: t.colors }, null, 2);

export function slugify(name: string) {
  return name.toLowerCase().normalize("NFD").replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 32) || "theme";
}
