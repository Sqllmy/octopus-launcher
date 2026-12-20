import { useEffect, useState } from "react";
import * as api from "./api";
import type { GameMetrics } from "./api";

/** Odpytuje backend o metryki gry co `ms` ms, dopóki `active`; błędy są ignorowane (panel pokazuje ostatnie dane). */
export function useGameMetrics(active: boolean, ms = 1500): GameMetrics | null {
  const [m, setM] = useState<GameMetrics | null>(null);
  useEffect(() => {
    if (!active) {
      setM(null);
      return;
    }
    let alive = true;
    const tick = () => api.gameMetrics().then((v) => alive && setM(v)).catch(() => {});
    tick();
    const id = window.setInterval(tick, ms);
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, [active, ms]);
  return m;
}
