import { Apple, Axe, BrickWall, Castle, Compass, Crown, FlaskConical, Flame, Gem, Mountain, Package, Pickaxe, Rocket, Shield, Snowflake, Star, Swords, Target, TreePine, Wheat, type LucideIcon } from "lucide-react";

/** Ikony profili (zapisywane w `instance.icon` jako klucz). Stare emoji mapują się na odpowiedniki. */
export const PROFILE_ICONS: Record<string, LucideIcon> = {
  pickaxe: Pickaxe,
  tree: TreePine,
  swords: Swords,
  flask: FlaskConical,
  castle: Castle,
  flame: Flame,
  gem: Gem,
  axe: Axe,
  bow: Target,
  shield: Shield,
  bricks: BrickWall,
  wheat: Wheat,
  apple: Apple,
  star: Star,
  mountain: Mountain,
  snow: Snowflake,
  rocket: Rocket,
  compass: Compass,
  crown: Crown,
  package: Package,
};

const LEGACY: Record<string, string> = {
  "⛏": "pickaxe", "🌲": "tree", "⚔": "swords", "🧪": "flask", "🏰": "castle", "🐙": "package", "🔥": "flame", "💎": "gem", "🪓": "axe", "🏹": "bow",
  "🛡": "shield", "🧱": "bricks", "🌾": "wheat", "🍎": "apple", "⭐": "star", "🌋": "mountain", "❄": "snow", "🚀": "rocket", "🧭": "compass", "👑": "crown", "📦": "package", "🧩": "pickaxe",
};

export const profileIcon = (key?: string | null): LucideIcon => PROFILE_ICONS[key ?? ""] ?? PROFILE_ICONS[LEGACY[key ?? ""] ?? ""] ?? Pickaxe;
export const normalizeIconKey = (key?: string | null): string => (key && key in PROFILE_ICONS ? key : (LEGACY[key ?? ""] ?? "pickaxe"));
