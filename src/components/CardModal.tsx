import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { ExternalLink, Maximize2, Minimize2, X } from "lucide-react";
import * as api from "../api";
import { useTranslation } from "../i18n";
import RichText from "./RichText";

export interface CardDetail {
  title: string;
  /** Kolumna / lista, z której pochodzi karta. */
  status: string;
  labels: { name: string; color: string }[];
  body: string;
  url: string;
}

/** Szczegóły karty Trello (Roadmapa i Dziennik zmian) z przełącznikiem pełnego ekranu. */
export default function CardModal({ card, onClose, startExpanded = false }: { card: CardDetail; onClose: () => void; startExpanded?: boolean }) {
  const { t } = useTranslation();
  const [full, setFull] = useState(startExpanded);

  useEffect(() => {
    const h = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
  }, [onClose]);

  return createPortal(
    <div className="modal-backdrop card-backdrop" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className={`modal glass card-modal ${full ? "full" : ""}`} role="dialog" aria-label={card.title}>
        <header>
          <div className="cm-title">
            <h2 title={card.title}>{card.title}</h2>
            <div className="cm-meta">
              {card.status && <span className="tag">{card.status}</span>}
              {card.labels.map((l, i) => (
                <span key={i} className={`rm-label c-${l.color || "none"}`} title={l.name}>
                  <i />
                  {l.name && <span>{l.name}</span>}
                </span>
              ))}
            </div>
          </div>
          <div className="cm-actions">
            {card.url && (
              <button className="x" onClick={() => api.openUrl(card.url).catch(() => {})} aria-label={t("card.openTrello")} title={t("card.openTrello")}>
                <ExternalLink size={17} />
              </button>
            )}
            <button className="x" onClick={() => setFull((f) => !f)} aria-label={full ? t("card.collapse") : t("card.expand")} title={full ? t("card.collapse") : t("card.expand")} aria-pressed={full}>
              {full ? <Minimize2 size={17} /> : <Maximize2 size={17} />}
            </button>
            <button className="x" onClick={onClose} aria-label={t("common.close")} title={t("common.close")}>
              <X size={18} />
            </button>
          </div>
        </header>
        <div className="cm-body">
          {card.body ? <RichText text={card.body} format="markdown" /> : <p className="muted">{t("card.noDescription")}</p>}
        </div>
      </div>
    </div>,
    document.body,
  );
}
