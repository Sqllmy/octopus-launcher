import { useEffect, useRef, useState } from "react";
import logo from "../assets/Octopus_logo.png";
import pkg from "../../package.json";
import { useTranslation } from "../i18n";
import { versionLabel } from "../util";

/** Minimalny czas ekspozycji ekranu startowego (ms); dłużej tylko, gdy stan aplikacji jeszcze się ładuje. */
const MIN_MS = 1400;
const OUT_MS = 520;
const START = typeof performance !== "undefined" ? performance.now() : 0;

/** Ekran startowy: wyłącznie duże logo, wersja i informacja o otwartym źródle (GPLv3); bez kart i paneli. */
export default function Splash({
  ready,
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

  return (
    <div className={`splash ${leaving ? "leaving" : ""}`}>
      <div className="splash-glow" />
      <div className="splash-center">
        <div className="splash-logo"><img src={logo} alt="Octopus Launcher" draggable={false} /></div>
        <div className="splash-ver">v{versionLabel(pkg.version)}</div>
        <p className="splash-note">{t("splash.openSource")}</p>
      </div>
    </div>
  );
}
