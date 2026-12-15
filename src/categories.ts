import type { ContentKind } from "./api";

/** Kategorie (tagi) Modrinth dla każdego typu treści. */
export const CATEGORIES: Record<ContentKind, string[]> = {
  mod: ["optimization", "technology", "adventure", "magic", "decoration", "equipment", "mobs", "worldgen", "storage", "food", "utility", "library"],
  modpack: ["lightweight", "optimization", "adventure", "technology", "magic", "quests", "combat", "multiplayer", "kitchen-sink"],
  shader: ["realistic", "semi-realistic", "vanilla-like", "cartoon", "fantasy"],
  resourcepack: ["16x", "32x", "64x", "128x", "vanilla-like", "realistic", "simplistic", "themed", "tweaks"],
};
