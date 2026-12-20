/**
 * Grupowanie wersji tej samej paczki na liście instancji (czysta logika, bez zależności od Reacta).
 * Dwie instancje należą do jednej rodziny, gdy ich nazwy różnią się wyłącznie końcowym oznaczeniem wersji.
 */

/** Jawne, bezpieczne aliasy (klucz po normalizacji → pełny klucz). Tylko skróty jednoznaczne dla znanych paczek. */
const ALIASES: Record<string, string> = {
  fo: "fabulously optimized",
};

/** Końcowy token wersji: `26.4`, `v1.2.3`, `1.21.1-fabric`, `rc1`, ewentualnie w nawiasach. */
const BRACKETED = /[\s\-_.]*[([{]\s*v?\d+(?:\.\d+)*[\w.+-]*\s*[)\]}]\s*$/i;
const BARE = /[\s\-_.]*(?<![a-z0-9])v?\d+(?:\.\d+)*(?:[-+._ ]?(?:alpha|beta|rc|pre|snapshot|fabric|forge|neoforge|quilt|hotfix|fix)[\w.-]*)?\s*$/i;

function clean(s: string): string {
  return s
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .replace(/[-_.]+/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

/** Rozdziela nazwę na bazę paczki i etykietę wersji (np. „Create 1.2.0” → `{ base: "Create", version: "1.2.0" }`). */
export function splitFamily(name: string): { base: string; version: string } {
  const full = name.trim();
  let base = full;
  const removed: string[] = [];
  for (let i = 0; i < 3; i++) {
    const m = BRACKETED.exec(base) ?? BARE.exec(base);
    if (!m || m.index === 0) break; // nazwa złożona wyłącznie z wersji zostaje bez zmian
    removed.unshift(m[0].replace(/^[\s\-_.([{]+|[\s)\]}]+$/g, ""));
    base = base.slice(0, m.index).trim();
  }
  if (!base) return { base: full, version: "" };
  return { base, version: removed.join(" ") };
}

/** Klucz rodziny: bez wielkości liter, diakrytyków, separatorów i końcowych wersji; z aliasami. */
export function familyKey(name: string): string {
  const k = clean(splitFamily(name).base).toLowerCase();
  return ALIASES[k] ?? k;
}

export interface FamilyItem {
  id: string;
  name: string;
  lastPlayed: number;
  created: number;
}

/**
 * Wyznacza sekcję docelową dla każdej instancji tak, aby wszystkie wersje jednej paczki trafiły w jedno miejsce.
 * `sectionOf` – dotychczasowa sekcja instancji; `favorites` – klucz sekcji ulubionych.
 * Rodzina z ≥ 2 członkami: jeśli którykolwiek jest w ulubionych → ulubione, inaczej sekcja ostatnio granego członka
 * (przy remisie – nowszego); pojedyncze instancje zostają bez zmian.
 */
export function consolidateSections(items: FamilyItem[], sectionOf: (id: string) => string, favorites: string): Map<string, string> {
  const fam = new Map<string, FamilyItem[]>();
  for (const i of items) {
    const k = familyKey(i.name);
    fam.set(k, [...(fam.get(k) ?? []), i]);
  }
  const out = new Map<string, string>();
  for (const i of items) out.set(i.id, sectionOf(i.id));
  for (const members of fam.values()) {
    if (members.length < 2) continue;
    const home = members.some((m) => sectionOf(m.id) === favorites)
      ? favorites
      : sectionOf([...members].sort((a, b) => b.lastPlayed - a.lastPlayed || b.created - a.created)[0].id);
    for (const m of members) out.set(m.id, home);
  }
  return out;
}
