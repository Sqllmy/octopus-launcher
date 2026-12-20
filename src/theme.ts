export type BuiltinTheme = "contrast" | "neutral" | "warm" | "edgerunner" | "santa" | "kaukaz" | "montblanc" | "polandia" | "alps" | "seas" | "alaska";
/** Motywy standardowe i specjalne (z dekoracjami tła) – kolejność = kolejność kafelków w UI. */
export const STANDARD_THEMES: BuiltinTheme[] = ["contrast", "neutral", "warm", "montblanc"];
export const SPECIAL_THEMES: BuiltinTheme[] = ["edgerunner", "santa", "kaukaz", "polandia", "alps", "seas", "alaska"];
export const BUILTIN_THEMES: BuiltinTheme[] = [...STANDARD_THEMES, ...SPECIAL_THEMES];

/** Migracja starych identyfikatorów motywów: dark → contrast, light/warm-light/warm_light → warm, neon → edgerunner. */
export function migrateTheme(id: string): string {
  switch (id) {
    case "dark":
      return "contrast";
    case "neon":
      return "edgerunner";
    case "light":
    case "warm-light":
    case "warm_light":
      return "warm";
    default:
      return id;
  }
}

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
  contrast: { bg: "#000000", panel: "#0a0a0a", sidebar: "#000000", border: "#8a8a8a", accent: "#ff5c5c", text: "#ffffff", muted: "#c4c4c4" },
  montblanc: { bg: "#eef3f8", panel: "#fafcfe", sidebar: "#ffffff", border: "#cbd7e3", accent: "#3d5f8a", text: "#1b2230", muted: "#5a6779" },
  polandia: { bg: "#0e0e11", panel: "#16161a", sidebar: "#121216", border: "#2e2e36", accent: "#dc143c", text: "#f6f6f8", muted: "#9a9aa6" },
  alps: { bg: "#0d1512", panel: "#141f1b", sidebar: "#101a16", border: "#2a3d35", accent: "#4fd1a5", text: "#f3efe3", muted: "#8fa59b" },
  seas: { bg: "#06131f", panel: "#0b1d2e", sidebar: "#081828", border: "#1d3a55", accent: "#2cc4e0", text: "#e6f4fa", muted: "#86a7ba" },
  alaska: { bg: "#070b1a", panel: "#0e1428", sidebar: "#0a1022", border: "#25304f", accent: "#5ef2c4", text: "#e9f1ff", muted: "#8b9ac0" },
  kaukaz: { bg: "#0b0f16", panel: "#121821", sidebar: "#0e131b", border: "#2b3647", accent: "#9ccbe0", text: "#e8edf3", muted: "#8995a5" },
  neutral: { bg: "#232323", panel: "#2d2d2d", sidebar: "#2d2d2d", border: "#474747", accent: "#e12525", text: "#ececec", muted: "#9a9a9a" },
  warm: { bg: "#e8e5de", panel: "#f3f1eb", sidebar: "#f3f1eb", border: "#d5d0c5", accent: "#c62828", text: "#1f1e1b", muted: "#6f6b61" },
  edgerunner: { bg: "#0a0713", panel: "#120d1f", sidebar: "#0e0a19", border: "#2d2150", accent: "#fcee0a", text: "#f0eaff", muted: "#8f84b3" },
  santa: { bg: "#0b1a14", panel: "#112a1f", sidebar: "#0f2419", border: "#24503b", accent: "#d42426", text: "#f6f1e7", muted: "#93b3a2" },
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
  el.style.colorScheme = scheme ?? (base === "warm" || base === "montblanc" ? "light" : "dark");
}

/** Stosuje motyw: "contrast" | "neutral" | "warm" | "edgerunner" | "santa" | "kaukaz" | "custom:<id>" (lub podgląd roboczy `draft`). */
export function applyTheme(rawPref: string, customs: CustomTheme[], draft?: CustomTheme | null) {
  const pref = migrateTheme(rawPref);
  const custom = draft ?? (pref.startsWith("custom:") ? customs.find((c) => c.id === pref.slice(7)) : undefined);
  let base: BuiltinTheme, vars: Record<string, string>, scheme: string | undefined;
  if (custom) {
    base = custom.base;
    vars = customVars(custom.colors);
    scheme = luminance(custom.colors.bg) > 0.4 ? "light" : "dark";
  } else {
    base = (BUILTIN_THEMES as string[]).includes(pref) ? (pref as BuiltinTheme) : "neutral";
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
    if (c?.base) {
      const b = migrateTheme(String(c.base));
      setTheme((BUILTIN_THEMES as string[]).includes(b) ? (b as BuiltinTheme) : "neutral", c.vars ?? {}, c.scheme);
    }
  } catch {
    /* ignoruj */
  }
}

export function parseTheme(text: string, fallbackId: string): CustomTheme {
  const d = JSON.parse(text);
  if (!d || typeof d !== "object") throw new Error("Invalid theme file");
  const mb = migrateTheme(String(d.base));
  const base: BuiltinTheme = (BUILTIN_THEMES as string[]).includes(mb) ? (mb as BuiltinTheme) : "neutral";
  const colors = { ...BASE_COLORS[base] };
  for (const k of COLOR_KEYS) if (typeof d.colors?.[k] === "string" && isHex(d.colors[k])) colors[k] = d.colors[k];
  return { id: fallbackId, name: String(d.name ?? fallbackId).slice(0, 40) || fallbackId, base, colors };
}

export const themeJson = (t: CustomTheme) => JSON.stringify({ name: t.name, base: t.base, colors: t.colors }, null, 2);

export function slugify(name: string) {
  return name.toLowerCase().normalize("NFD").replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 32) || "theme";
}
