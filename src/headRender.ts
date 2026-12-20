/**
 * Deterministyczny renderer głowy gracza z prawdziwej tekstury skina.
 * Twarz 8×8 z (8, 8) + nakładka (hat) 8×8 z (40, 8); skiny HD skalujemy współczynnikiem width/64,
 * a stare skiny 64×32 mają głowę w tym samym miejscu (różnią się tylko brakiem drugich warstw ciała).
 * Wynik to kompozyt 8·s × 8·s px, rysowany później bez wygładzania (canvas 2D, bez CSS 3D/DMA-BUF).
 */

export type HeadSource = { uuid: string; data: string };

/** FNV-1a po treści data URL – wersja skina w kluczu cache (zmiana skina = nowy klucz). */
export function skinHash(data: string): string {
  let h = 0x811c9dc5;
  for (let i = 0; i < data.length; i++) {
    h ^= data.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return `${data.length.toString(36)}-${h.toString(36)}`;
}

/** Sprawdza wymiary: 64×64 / 64×32 oraz ich wielokrotności całkowite (HD). */
export function validSkinSize(w: number, h: number): boolean {
  return w >= 64 && w % 64 === 0 && (h === w || h * 2 === w);
}

/** Prostokąty źródłowe (w jednostkach tekstury 64 px) dla bazy i nakładki głowy. */
export const HEAD_BASE = { x: 8, y: 8, w: 8, h: 8 } as const;
export const HEAD_HAT = { x: 40, y: 8, w: 8, h: 8 } as const;

const composites = new Map<string, HTMLCanvasElement>();

function loadImage(src: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error("skin decode"));
    img.src = src;
  });
}

/** Składa twarz + nakładkę w jeden kafel; `null`, jeśli tekstura jest nieprawidłowa. Wynik jest cache'owany (uuid + hash). */
export async function headComposite(src: HeadSource): Promise<HTMLCanvasElement | null> {
  const key = `${src.uuid}|${skinHash(src.data)}`;
  const hit = composites.get(key);
  if (hit) return hit;
  let img: HTMLImageElement;
  try {
    img = await loadImage(src.data);
  } catch {
    return null;
  }
  const w = img.naturalWidth;
  const h = img.naturalHeight;
  if (!validSkinSize(w, h)) return null;
  const s = w / 64;
  const c = document.createElement("canvas");
  c.width = 8 * s;
  c.height = 8 * s;
  const ctx = c.getContext("2d");
  if (!ctx) return null;
  ctx.imageSmoothingEnabled = false;
  const draw = (r: { x: number; y: number; w: number; h: number }) =>
    ctx.drawImage(img, r.x * s, r.y * s, r.w * s, r.h * s, 0, 0, 8 * s, 8 * s);
  draw(HEAD_BASE);
  // baza twarzy jest zawsze nieprzezroczysta (część skinów ma tam alfa<1) – wymuszamy alfa=255 przed nakładką
  const px = ctx.getImageData(0, 0, c.width, c.height);
  for (let i = 3; i < px.data.length; i += 4) px.data[i] = 255;
  ctx.putImageData(px, 0, 0);
  draw(HEAD_HAT); // nakładka z przezroczystością – źródłowe alfa zostaje zachowane
  if (composites.size > 64) composites.clear();
  composites.set(key, c);
  return c;
}

/** Rysuje kompozyt na canvasie o rozmiarze fizycznym `px` (całkowita liczba pikseli, bez wygładzania). */
export function paintHead(canvas: HTMLCanvasElement, tile: HTMLCanvasElement, px: number) {
  canvas.width = px;
  canvas.height = px;
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  ctx.imageSmoothingEnabled = false;
  ctx.clearRect(0, 0, px, px);
  ctx.drawImage(tile, 0, 0, tile.width, tile.height, 0, 0, px, px);
}
