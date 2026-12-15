import { Boxes, RefreshCw, ShieldCheck, Sparkles } from "lucide-react";
import { useTranslation } from "../i18n";
import logo from "../assets/Octopus_logo.png";

const FEATURES = [
  { key: "f1", Icon: Boxes },
  { key: "f2", Icon: ShieldCheck },
  { key: "f3", Icon: Sparkles },
  { key: "f4", Icon: RefreshCw },
] as const;

/** Obowiązkowy ekran powitalny przy pierwszym uruchomieniu (zatwierdzenie zapisuje `introCompleted`). */
export default function Intro({ onDone }: { onDone: () => void }) {
  const { t } = useTranslation();
  return (
    <div className="wizard intro" role="dialog" aria-modal="true" aria-label={t("intro.title")}>
      <div className="wizard-card panel intro-card">
        <img className="wizard-logo" src={logo} alt="" draggable={false} />
        <div className="intro-head">
          <h1>{t("intro.title")}</h1>
          <p className="muted">{t("intro.subtitle")}</p>
        </div>
        <div className="intro-grid">
          {FEATURES.map(({ key, Icon }) => (
            <div key={key} className="intro-feat">
              <span className="intro-ic"><Icon size={20} /></span>
              <div>
                <b>{t(`intro.${key}.title`)}</b>
                <p className="muted small">{t(`intro.${key}.text`)}</p>
              </div>
            </div>
          ))}
        </div>
        <div className="wizard-actions">
          <span className="spacer" />
          <button className="primary" autoFocus onClick={onDone}>{t("intro.start")}</button>
        </div>
      </div>
    </div>
  );
}
