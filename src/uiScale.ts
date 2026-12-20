import { currentMonitor } from "@tauri-apps/api/window";
import { getCurrentWebview } from "@tauri-apps/api/webview";

/** Dozwolone skale ręczne (w %). 0 w ustawieniach oznacza skalę automatyczną. */
export const UI_SCALES = [50, 75, 100, 125, 150, 175, 200] as const;

/**
 * Skala automatyczna z fizycznego rozmiaru monitora (niezależnego od aktualnego zoomu webview).
 * Projekt interfejsu zakłada ok. 1600×1200 px logicznych: na 1080p daje ~90%, na małych ekranach min. 80%.
 */
export async function autoScale(): Promise<number> {
  try {
    const m = await currentMonitor();
    if (!m) return 1;
    const w = m.size.width / m.scaleFactor;
    const h = m.size.height / m.scaleFactor;
    const raw = Math.min(w / 1600, h / 1200);
    return Math.round(Math.min(1.2, Math.max(0.8, raw)) * 20) / 20;
  } catch {
    return 1;
  }
}

/** Stosuje skalę interfejsu (0 = auto). Zwraca zastosowany współczynnik. */
export async function applyUiScale(percent: number): Promise<number> {
  const factor = percent > 0 ? Math.min(2, Math.max(0.5, percent / 100)) : await autoScale();
  try {
    await getCurrentWebview().setZoom(factor);
    document.documentElement.style.removeProperty("zoom");
  } catch {
    // brak uprawnienia/wsparcia webview – awaryjnie zoom CSS
    document.documentElement.style.setProperty("zoom", String(factor));
  }
  return factor;
}
