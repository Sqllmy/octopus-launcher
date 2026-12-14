import { useEffect, useRef, useState } from "react";
import logo from "../assets/Octopus_logo.png";
import { useTranslation } from "../i18n";

/** Minimalny czas ekspozycji ekranu startowego (ms); dłużej tylko, gdy stan aplikacji jeszcze się ładuje. */
const MIN_MS = 1400;
const OUT_MS = 520;
const START = typeof performance !== "undefined" ? performance.now() : 0;

/** Ekran startowy: motyw z cache, pulsująca poświata, logo, pasek inicjalizacji i kinowe wyjście. */
export default function Splash({
  ready,
  channel,
  onDone,
  onLeaving,
}: {
  ready: boolean;
  theme?: string;
  channel?: string;
  onDone: () => void;
  onLeaving: () => void;
}) {
  const { t } = useTranslation();
  const [leaving, setLeaving] = useState(false);
  const started = useRef(false);

  useEffect(() => {
    if (!ready || started.current) return;
    started.current = true;
    const wait = Math.max(0, MIN_MS - (performance.now() - START));
    const t1 = setTimeout(() => {
      setLeaving(true);
      onLeaving();
    }, wait);
    const t2 = setTimeout(onDone, wait + OUT_MS);
    return () => {
      clearTimeout(t1);
      clearTimeout(t2);
      started.current = false;
    };
  }, [ready, onDone, onLeaving]);

  const label = channel ? t(`settings.gen.channel.${channel}`) : "";

  return (
    <div className={`splash ${leaving ? "leaving" : ""}`}>
      <div className="splash-glow" />
      <div className="splash-center">
        <div className="splash-logo"><img src={logo} alt="" draggable={false} /></div>
        <div className="splash-title">OCTOPUS LAUNCHER</div>
        <div className="splash-status">
          <span>{ready ? t("splash.ready") : t("splash.loading")}</span>
          {label && <span className="splash-chan">{label}</span>}
        </div>
        <div className="splash-bar"><i /></div>
      </div>
    </div>
  );
}
