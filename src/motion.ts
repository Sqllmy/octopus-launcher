/** Sterowanie animacjami teł motywów specjalnych: włączone / wstrzymane / wyłączone (atrybut `data-anim` na <html>). */
export type MotionState = "on" | "paused" | "off";

export interface MotionInput {
  /** Ustawienie użytkownika (Funkcje → Animowane tła). */
  enabled: boolean;
  /** `prefers-reduced-motion: reduce`. */
  reducedMotion: boolean;
  /** Okno launchera ma fokus i jest widoczne. */
  active: boolean;
  /** Gra jest uruchomiona – launcher nie powinien zużywać GPU/CPU na dekoracje. */
  gameRunning: boolean;
}

export function motionState(i: MotionInput): MotionState {
  if (!i.enabled || i.reducedMotion) return "off";
  if (!i.active || i.gameRunning) return "paused";
  return "on";
}

export function applyMotion(state: MotionState) {
  document.documentElement.dataset.anim = state;
}
