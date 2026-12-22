import type { Loader } from "./api";

export const LOADER_LABEL: Record<Loader, string> = {
  vanilla: "Vanilla",
  fabric: "Fabric",
  forge: "Forge",
  neoforge: "NeoForge",
};

export function fmtPlaytime(secs: number): string {
  if (secs < 60) return "0 min";
  const h = Math.floor(secs / 3600);
  const m = Math.floor((secs % 3600) / 60);
  return h > 0 ? `${h} h ${m} min` : `${m} min`;
}

export function fmtDate(unix: number, locale?: string): string {
  return unix ? new Date(unix * 1000).toLocaleDateString(locale) : "—";
}

export function fmtIso(iso: string, locale?: string): string {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? "—" : d.toLocaleDateString(locale);
}

export function fmtCount(n: number): string {
  if (n >= 1e9) return `${(n / 1e9).toFixed(1)}B`;
  if (n >= 1e6) return `${(n / 1e6).toFixed(1)}M`;
  if (n >= 1e3) return `${(n / 1e3).toFixed(1)}k`;
  return String(n);
}

export function fmtSize(bytes: number): string {
  if (bytes >= 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024 / 1024).toFixed(1)} GB`;
  if (bytes >= 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  return `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

/** Wczytuje obraz (PNG/JPG/WebP), kadruje do kwadratu i skaluje do 128 px → PNG jako data URL. */
export function fileToIconDataUrl(file: File, size = 128): Promise<string> {
  return new Promise((resolve, reject) => {
    const url = URL.createObjectURL(file);
    const img = new Image();
    img.onload = () => {
      const side = Math.min(img.width, img.height);
      const c = document.createElement("canvas");
      c.width = c.height = size;
      const ctx = c.getContext("2d")!;
      ctx.imageSmoothingQuality = "high";
      ctx.drawImage(img, (img.width - side) / 2, (img.height - side) / 2, side, side, 0, 0, size, size);
      URL.revokeObjectURL(url);
      resolve(c.toDataURL("image/png"));
    };
    img.onerror = () => {
      URL.revokeObjectURL(url);
      reject(new Error("Image load failed"));
    };
    img.src = url;
  });
}

/** Czy wersja to kompilacja testowa `notr` (np. `0.1.0-notr.6`); lustro `octohub::is_notr_version`. */
export function isNotrVersion(v: string): boolean {
  return /-(notr|nightly)(\.|-|\+|$)/.test(v);
}

/** Czas z API: ISO-8601 albo sekundy unixowe jako tekst → Date (null, gdy brak lub błędny). */
export function parseUpdated(v: string): Date | null {
  if (!v) return null;
  const d = /^\d+$/.test(v) ? new Date(Number(v) * 1000) : new Date(v);
  return Number.isNaN(d.getTime()) ? null : d;
}

/** Względna data („3 dni temu”) w języku interfejsu. */
export function fmtRelative(v: string, locale?: string): string {
  const d = parseUpdated(v);
  if (!d) return "";
  const diff = (d.getTime() - Date.now()) / 1000;
  const rtf = new Intl.RelativeTimeFormat(locale, { numeric: "auto" });
  const steps: [Intl.RelativeTimeFormatUnit, number][] = [["year", 31536000], ["month", 2592000], ["week", 604800], ["day", 86400], ["hour", 3600], ["minute", 60]];
  for (const [unit, sec] of steps) if (Math.abs(diff) >= sec) return rtf.format(Math.round(diff / sec), unit);
  return rtf.format(0, "second");
}

/** Porównanie numerów wersji Minecrafta, malejąco (1.21.4 przed 1.20.1). */
export function cmpMcDesc(a: string, b: string): number {
  const k = (v: string) => v.split(/[^0-9]+/).filter(Boolean).map(Number);
  const [x, y] = [k(a), k(b)];
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    const d = (y[i] ?? 0) - (x[i] ?? 0);
    if (d) return d;
  }
  return 0;
}

/** Porównanie wersji SemVer (z przyrostkiem pre-release): <0, 0, >0; lustro `launcher_update::cmp_versions`. */
export function cmpSemver(a: string, b: string): number {
  const parse = (v: string) => {
    const [core, pre] = v.trim().replace(/^v/, "").split("+")[0].split(/-(.*)/s);
    let ids = pre ? pre.split(".") : [];
    // `rc2` / `nightly1` ≡ `rc.2` / `nightly.1` (porównanie liczbowe); lustro `normalize_pre`
    const m = ids[0] && /^(rc|nightly|notr)(\d+)$/i.exec(ids[0]);
    if (m) ids = [m[1].toLowerCase(), m[2], ...ids.slice(1)];
    return { n: core.split(".").map((x) => parseInt(x, 10) || 0), pre: ids };
  };
  const [x, y] = [parse(a), parse(b)];
  for (let i = 0; i < 3; i++) if ((x.n[i] ?? 0) !== (y.n[i] ?? 0)) return (x.n[i] ?? 0) - (y.n[i] ?? 0);
  if (!x.pre.length || !y.pre.length) return x.pre.length === y.pre.length ? 0 : x.pre.length ? -1 : 1;
  for (let i = 0; i < Math.min(x.pre.length, y.pre.length); i++) {
    const [p, q] = [x.pre[i], y.pre[i]];
    const [pn, qn] = [/^\d+$/.test(p), /^\d+$/.test(q)];
    if (pn && qn && +p !== +q) return +p - +q;
    if (pn !== qn) return pn ? -1 : 1;
    if (!pn && p !== q) return p < q ? -1 : 1;
  }
  return x.pre.length - y.pre.length;
}

/** Naruszenia polityki wersjonowania (`docs/versioning.md`); lustro `launcher_update::policy_issues`. */
export function policyIssues(version: string): string[] {
  const v = version.trim().replace(/^v/, "").split("+")[0];
  const i = v.indexOf("-");
  const core = i < 0 ? v : v.slice(0, i);
  const pre = i < 0 ? null : v.slice(i + 1);
  const nums = core.split(".");
  if (nums.length !== 3 || nums.some((n) => !/^\d+$/.test(n))) return ["invalid"];
  const out: string[] = [];
  const zero = (n: string) => /^0\d+$/.test(n);
  if (nums.some(zero) || (pre !== null && pre.split(".").some(zero))) out.push("leadingZero");
  const first = pre?.split(".")[0]?.toLowerCase() ?? "";
  if (first.startsWith("rc")) {
    if (/^rc\d+$/.test(first)) out.push("rcNoDot");
    if (nums[2] !== "0") out.push("rcOnPatch");
  }
  return out;
}

export type Channel = "stable" | "rc" | "nightly";

/** Kanał, do którego należy dana wersja (lustro `launcher_update::channel_of`); `null` dla nieprawidłowego numeru. */
export function channelOf(version: string, prereleaseFlag = false): Channel | null {
  const m = /^v?\d+\.\d+\.\d+(?:-([^+]*))?(?:\+.*)?$/.exec(version.trim());
  if (!m) return null;
  if (!m[1]) return prereleaseFlag ? "nightly" : "stable";
  return /^rc(\.|\d|$)/i.test(m[1]) ? "rc" : "nightly";
}

/** Etykieta wersji w UI: pełne wydanie (bez przyrostka) dostaje dopisek „Stable”. */
export function versionLabel(v: string): string {
  return v && !/[-+]/.test(v) ? `${v} Stable` : v;
}

/** Czy wersja MC obsługuje natywny Quick Play (1.20+, snapshoty od 23w14a); lustro `launch::supports_quick_play`. */
export function supportsQuickPlay(mc: string): boolean {
  const snap = /^(\d{2})w(\d{2})/.exec(mc);
  if (snap) return +snap[1] > 23 || (+snap[1] === 23 && +snap[2] >= 14);
  const m = /^(\d+)(?:\.(\d+))?/.exec(mc);
  if (!m) return false;
  return +m[1] === 1 ? +(m[2] ?? 0) >= 20 : +m[1] > 1;
}
