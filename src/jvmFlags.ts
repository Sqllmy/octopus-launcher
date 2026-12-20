/** Katalog flag JVM z opisami (klucze i18n `jvm.flag.<id>.*`) oraz walidator konfliktów. Bez zależności – testowalny w node. */

export type JvmGroup = "gc" | "tuning" | "memory" | "misc";

export interface JvmFlag {
  id: string;
  args: string;
  group: JvmGroup;
  /** Najniższa / najwyższa wersja Javy (major), na której flaga działa bez ostrzeżeń. */
  min?: number;
  max?: number;
  /** Bezpieczna na każdej wspieranej Javie i niezmieniająca zużycia pamięci w istotny sposób. */
  safe?: boolean;
}

export const JVM_FLAGS: JvmFlag[] = [
  { id: "g1", args: "-XX:+UseG1GC", group: "gc", safe: true },
  { id: "parallel", args: "-XX:+UseParallelGC", group: "gc" },
  { id: "zgc", args: "-XX:+UseZGC", group: "gc", min: 17 },
  { id: "zgcGen", args: "-XX:+UseZGC -XX:+ZGenerational", group: "gc", min: 21, max: 22 },
  { id: "shenandoah", args: "-XX:+UseShenandoahGC", group: "gc", min: 17 },
  { id: "pause", args: "-XX:MaxGCPauseMillis=100", group: "tuning", safe: true },
  { id: "parallelRef", args: "-XX:+ParallelRefProcEnabled", group: "tuning", safe: true },
  { id: "noExplicitGc", args: "-XX:+DisableExplicitGC", group: "tuning", safe: true },
  { id: "strDedup", args: "-XX:+UseStringDeduplication", group: "tuning", min: 11 },
  { id: "preTouch", args: "-XX:+AlwaysPreTouch", group: "memory" },
  { id: "codeCache", args: "-XX:ReservedCodeCacheSize=512m", group: "memory", min: 9 },
  { id: "compactHeaders", args: "-XX:+UseCompactObjectHeaders", group: "memory", min: 25 },
  { id: "largePages", args: "-XX:+UseLargePages", group: "memory" },
  { id: "noPerfShm", args: "-XX:+PerfDisableSharedMem", group: "misc", safe: true },
  { id: "utf8", args: "-Dfile.encoding=UTF-8", group: "misc", safe: true },
  { id: "log4j", args: "-Dlog4j2.formatMsgNoLookups=true", group: "misc", safe: true },
];

export const JVM_GROUPS: JvmGroup[] = ["gc", "tuning", "memory", "misc"];

export const tokens = (s: string): string[] => s.split(/\s+/).filter(Boolean);

export function flagOn(value: string, f: JvmFlag): boolean {
  const have = new Set(tokens(value));
  return tokens(f.args).every((a) => have.has(a));
}

/** Włącza/wyłącza flagę (dokłada lub usuwa dokładne tokeny); przy wyborze kolektora usuwa pozostałe kolektory. */
export function toggleFlag(value: string, f: JvmFlag, on: boolean): string {
  let cur = tokens(value);
  const mine = new Set(tokens(f.args));
  if (!on) return cur.filter((a) => !mine.has(a)).join(" ");
  if (f.group === "gc") {
    const others = new Set(JVM_FLAGS.filter((o) => o.group === "gc" && o.id !== f.id).flatMap((o) => tokens(o.args)));
    cur = cur.filter((a) => !others.has(a) || mine.has(a));
  }
  for (const a of tokens(f.args)) if (!cur.includes(a)) cur.push(a);
  return cur.join(" ");
}

export type JvmWarning = { code: "multiGc" | "heap" | "contradict" | "duplicate" | "zgenNoZgc" | "badToken"; detail?: string };

const GC_RE = /^-XX:\+Use(G1|Parallel|Serial|Z|Shenandoah|ConcMarkSweep)GC$/;

/** Ostrzeżenia o konfliktach w ręcznie edytowanych argumentach (nie blokują zapisu). */
export function analyzeJvmArgs(value: string): JvmWarning[] {
  const out: JvmWarning[] = [];
  const toks = tokens(value);
  const gcs = new Set(toks.filter((a) => GC_RE.test(a)));
  if (gcs.size > 1) out.push({ code: "multiGc", detail: [...gcs].join(", ") });
  const heap = toks.filter((a) => /^-(Xmx|Xms|Xmn)/.test(a));
  if (heap.length) out.push({ code: "heap", detail: heap.join(", ") });
  const seen = new Set<string>();
  const dup = new Set<string>();
  for (const a of toks) (seen.has(a) ? dup : seen).add(a);
  if (dup.size) out.push({ code: "duplicate", detail: [...dup].join(", ") });
  for (const a of toks) {
    const m = /^-XX:\+(\w+)$/.exec(a);
    if (m && seen.has(`-XX:-${m[1]}`)) out.push({ code: "contradict", detail: m[1] });
  }
  if (toks.includes("-XX:+ZGenerational") && !toks.includes("-XX:+UseZGC")) out.push({ code: "zgenNoZgc" });
  const bad = toks.filter((a) => !a.startsWith("-"));
  if (bad.length) out.push({ code: "badToken", detail: bad.join(", ") });
  return out;
}
