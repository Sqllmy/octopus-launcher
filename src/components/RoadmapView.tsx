import { useCallback, useEffect, useState } from "react";
import { ExternalLink, RefreshCw } from "lucide-react";
import * as api from "../api";
import type { Roadmap, RoadmapCard } from "../api";
import { useTranslation } from "../i18n";
import CardModal, { type CardDetail } from "./CardModal";

/** Znane nazwy list Trello → klucze tłumaczeń (reszta wyświetlana bez zmian). */
const COLUMN_KEYS: Record<string, string> = {
  ideas: "roadmap.col.ideas",
  planned: "roadmap.col.planned",
  inprogress: "roadmap.col.inprogress",
  done: "roadmap.col.done",
};
const norm = (s: string) => s.toLowerCase().replace(/[^a-z]/g, "");

const PREVIEW = 220;

function Card({ card, onOpen }: { card: RoadmapCard; onOpen: () => void }) {
  const preview = card.desc.length > PREVIEW ? card.desc.slice(0, PREVIEW).trimEnd() + "…" : card.desc;
  return (
    <article className="rm-card clickable" role="button" tabIndex={0} onClick={onOpen} onKeyDown={(e) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), onOpen())}>
      <h4 title={card.name}>{card.name}</h4>
      {preview && <p className="rm-desc">{preview}</p>}
      {card.labels.length > 0 && (
        <div className="rm-labels">
          {card.labels.map((l, i) => (
            <span key={i} className={`rm-label c-${l.color || "none"}`} title={l.name}>
              <i />
              {l.name && <span>{l.name}</span>}
            </span>
          ))}
        </div>
      )}
    </article>
  );
}

function Skeleton() {
  return (
    <div className="rm-board" aria-busy="true">
      {[3, 2, 2, 3].map((n, i) => (
        <section key={i} className="rm-col">
          <div className="rm-col-head"><span className="rm-sk" style={{ width: "50%", height: 14 }} /></div>
          <div className="rm-cards">
            {Array.from({ length: n }, (_, k) => (
              <div key={k} className="rm-card">
                <span className="rm-sk" style={{ width: "80%", height: 13 }} />
                <span className="rm-sk" style={{ width: "95%", height: 10 }} />
                <span className="rm-sk" style={{ width: "60%", height: 10 }} />
              </div>
            ))}
          </div>
        </section>
      ))}
    </div>
  );
}

/** Roadmapa projektu: kolumny i karty z publicznej tablicy Trello (dane pobiera backend). */
export default function RoadmapView() {
  const { t, lang } = useTranslation();
  const [data, setData] = useState<Roadmap | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [open, setOpen] = useState<CardDetail | null>(null);

  const load = useCallback(async (force: boolean) => {
    setLoading(true);
    setError(null);
    try {
      setData(await api.getRoadmap(force));
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, []);
  useEffect(() => {
    void load(false);
  }, [load]);

  const boardUrl = data?.boardUrl ?? "https://trello.com/b/hcJs9MOt";
  const openBoard = () => api.openUrl(boardUrl).catch(() => {});

  return (
    <div className="page">
      <div className="section-head">
        <div>
          <h1>{t("roadmap.title")}</h1>
          <span className="muted">
            {data && !error
              ? t("roadmap.updated", { time: new Date(data.fetchedAt * 1000).toLocaleTimeString(lang, { hour: "2-digit", minute: "2-digit" }) })
              : t("roadmap.subtitle")}
          </span>
        </div>
        <div className="btn-row">
          <button className="ghost" onClick={openBoard}><ExternalLink size={15} className="ic" />{t("roadmap.openBoard")}</button>
          <button className="ghost" disabled={loading} onClick={() => void load(true)}>
            <RefreshCw size={15} className={`ic ${loading ? "spin-ic" : ""}`} />{t("roadmap.refresh")}
          </button>
        </div>
      </div>

      {loading && !data && <Skeleton />}

      {error && (
        <div className="rm-error panel pad-lg">
          <b>{t("roadmap.errorTitle")}</b>
          <span className="muted">{t("roadmap.error")}</span>
          <small className="muted rm-err-detail">{error}</small>
          <div className="btn-row">
            <button className="primary" disabled={loading} onClick={() => void load(true)}>{t("roadmap.retry")}</button>
            <button className="ghost" onClick={openBoard}><ExternalLink size={15} className="ic" />{t("roadmap.openBoard")}</button>
          </div>
        </div>
      )}

      {data && !error && (
        data.columns.length === 0 ? (
          <div className="notice">{t("roadmap.empty")}</div>
        ) : (
          <div className="rm-board">
            {data.columns.map((c) => {
              const key = COLUMN_KEYS[norm(c.name)];
              return (
                <section key={c.id} className="rm-col">
                  <div className="rm-col-head">
                    <h3 title={c.name}>{key ? t(key) : c.name}</h3>
                    <span className="rm-count">{c.cards.length}</span>
                  </div>
                  <div className="rm-cards">
                    {c.cards.length === 0 ? <p className="muted small rm-empty">{t("roadmap.emptyColumn")}</p> : c.cards.map((card) => <Card key={card.id} card={card} onOpen={() => setOpen({ title: card.name, status: key ? t(key) : c.name, labels: card.labels, body: card.desc, url: card.url })} />)}
                  </div>
                </section>
              );
            })}
          </div>
        )
      )}
      {open && <CardModal card={open} onClose={() => setOpen(null)} />}
    </div>
  );
}
