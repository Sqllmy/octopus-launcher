import type { CSSProperties } from "react";

/** Kolumna/wiersz (w kafelkach 8×8 px) ściany w teksturze skina 64×64. */
const FACES: Record<string, [number, number]> = {
  top: [1, 0],
  bottom: [2, 0],
  right: [0, 1],
  front: [1, 1],
  left: [2, 1],
  back: [3, 1],
};

function Cube({ layer }: { layer: "base" | "hat" }) {
  return (
    <span className={`h3-cube ${layer}`}>
      {Object.entries(FACES).map(([name, [col, row]]) => (
        <i
          key={name}
          className={`h3-face f-${name}`}
          style={{ "--bx": col + (layer === "hat" ? 4 : 0), "--by": row } as CSSProperties}
        />
      ))}
    </span>
  );
}

/** Głowa gracza jako sześcian 3D (CSS) z warstwą bazową i nakładką (hat). Tekstura: data URL PNG 64×64. */
export default function Head3D({ src, size = 34, className = "" }: { src: string; size?: number; className?: string }) {
  const s = Math.round(size * 0.6);
  return (
    <span className={`head3d ${className}`} style={{ width: size, height: size, "--s": `${s}px`, "--tex": `url("${src}")` } as CSSProperties} aria-hidden="true">
      <span className="h3-scene">
        <Cube layer="base" />
        <Cube layer="hat" />
      </span>
    </span>
  );
}
