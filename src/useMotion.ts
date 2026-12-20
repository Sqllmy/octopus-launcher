import { useEffect, useState } from "react";
import { applyMotion, motionState } from "./motion";

/** Ustawia `html[data-anim]`: animacje teł są wstrzymywane bez fokusu okna i podczas gry, wyłączane przez ustawienie / reduced-motion. */
export function useMotion(enabled: boolean, gameRunning: boolean) {
  const [active, setActive] = useState(() => document.hasFocus() && !document.hidden);
  const [reduced, setReduced] = useState(() => window.matchMedia("(prefers-reduced-motion: reduce)").matches);

  useEffect(() => {
    const update = () => setActive(document.hasFocus() && !document.hidden);
    window.addEventListener("focus", update);
    window.addEventListener("blur", update);
    document.addEventListener("visibilitychange", update);
    const mq = window.matchMedia("(prefers-reduced-motion: reduce)");
    const onMq = () => setReduced(mq.matches);
    mq.addEventListener("change", onMq);
    return () => {
      window.removeEventListener("focus", update);
      window.removeEventListener("blur", update);
      document.removeEventListener("visibilitychange", update);
      mq.removeEventListener("change", onMq);
    };
  }, []);

  useEffect(() => {
    applyMotion(motionState({ enabled, reducedMotion: reduced, active, gameRunning }));
  }, [enabled, reduced, active, gameRunning]);
}
