import type { Favorite, Instance } from "./api";

export const FAV_LOADERS = ["fabric", "forge", "neoforge", "quilt", "any"] as const;

/** Czy ulubiona pozycja pasuje do wersji MC i loadera instancji (lustro `favorites::matches`). */
export function favMatches(f: Favorite, inst: Pick<Instance, "mcVersion" | "loader">): boolean {
  const mc = f.mcVersions.length === 0 || f.mcVersions.includes(inst.mcVersion);
  const ld = f.loaders.length === 0 || f.loaders.includes("any") || f.loaders.includes(inst.loader);
  return mc && ld && (f.kind !== "mod" || inst.loader !== "vanilla");
}
