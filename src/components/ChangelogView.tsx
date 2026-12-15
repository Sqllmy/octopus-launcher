import { useCallback, useEffect, useState } from "react";
import { ExternalLink, Maximize2, RefreshCw } from "lucide-react";
import * as api from "../api";
import type { ChangelogEntry, Roadmap } from "../api";
import { useTranslation } from "../i18n";
import CardModal from "./CardModal";
import RichText from "./RichText";

/** Dziennik zmian: karty z listy „Fixes” tablicy Trello, najnowsza na górze. */
export default function ChangelogView() {
  const { t, lang } = useTranslation();
  const [data, setData] = useState<Roadmap | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [open, setOpen] = useState<ChangelogEntry | null>(null);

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
  const list = data?.changelog ?? [];

  return (
    <div className="page">
      <div className="section-head">
        <div>
          <h1>{t("changelog.title")}</h1>
          <span className="muted">
            {data && !error
              ? t("roadmap.updated", { time: new Date(data.fetchedAt * 1000).toLocaleTimeString(lang, { hour: "2-digit", minute: "2-digit" }) })
              : t("changelog.subtitle")}
          </span>
        </div>
        <div className="btn-row">
          <button className="ghost" onClick={() => api.openUrl(boardUrl).catch(() => {})}><ExternalLink size={15} className="ic" />{t("roadmap.openBoard")}</button>
          <button className="ghost" disabled={loading} onClick={() => void load(true)}>
            <RefreshCw size={15} className={`ic ${loading ? "spin-ic" : ""}`} />{t("roadmap.refresh")}
          </button>
        </div>
      </div>

      {loading && !data && (
        <div className="cl-list" aria-busy="true">
          {[0, 1].map((i) => (
            <div key={i} className="cl-card panel">
              <span className="rm-sk" style={{ width: "30%", height: 16 }} />
              <span className="rm-sk" style={{ width: "90%", height: 11 }} />
              <span className="rm-sk" style={{ width: "70%", height: 11 }} />
            </div>
          ))}
        </div>
      )}

      {error && (
        <div className="rm-error panel pad-lg">
          <b>{t("roadmap.errorTitle")}</b>
          <span className="muted">{t("roadmap.error")}</span>
          <small className="muted rm-err-detail">{error}</small>
          <div className="btn-row">
            <button className="primary" disabled={loading} onClick={() => void load(true)}>{t("roadmap.retry")}</button>
          </div>
        </div>
      )}

      {data && !error && (list.length === 0 ? (
        <div className="notice">{t("changelog.empty")}</div>
      ) : (
        <div className="cl-list">
          {list.map((e, i) => (
            <article key={e.id} className="cl-card panel">
              <header>
                <h3>{e.version}</h3>
                {i === 0 && <span className="tag cl-latest">{t("changelog.latest")}</span>}
                {e.labels.map((l, k) => (
                  <span key={k} className={`rm-label c-${l.color || "none"}`} title={l.name}>
                    <i />
                    {l.name && <span>{l.name}</span>}
                  </span>
                ))}
                <button className="ghost sm cl-expand" onClick={() => setOpen(e)} title={t("card.expand")}>
                  <Maximize2 size={14} className="ic" />{t("card.expand")}
                </button>
              </header>
              <div className="cl-body">
                {e.body ? <RichText text={e.body} format="markdown" /> : <p className="muted">{t("card.noDescription")}</p>}
              </div>
            </article>
          ))}
        </div>
      ))}

      {open && <CardModal card={{ title: open.version, status: open.list, labels: open.labels, body: open.body, url: open.url }} onClose={() => setOpen(null)} startExpanded />}
    </div>
  );
}
