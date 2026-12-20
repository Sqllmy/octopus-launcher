import { useCallback, useEffect, useState } from "react";
import { AlertTriangle, ClipboardCopy, ExternalLink, Bug, RefreshCw, Wrench } from "lucide-react";
import * as api from "../api";
import type { Analysis, DiagnosticIssue, RepairCandidate, RepairPlan, Settings } from "../api";
import { useTranslation } from "../i18n";
import Modal from "./Modal";
import { useToast } from "./mediaCommon";

/** Diagnostyka profilu: analiza logów offline, bezpieczna naprawa modów i „Ask AI (Beta)” (kopiuje prompt). */
export default function DiagnosticsPanel({ instanceId, settings, onRepaired }: { instanceId: string; settings: Settings; onRepaired?: () => void }) {
  const { t } = useTranslation();
  const toast = useToast();
  const [data, setData] = useState<Analysis | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [working, setWorking] = useState<string | null>(null);
  const [plan, setPlan] = useState<{ issue: DiagnosticIssue; plan: RepairPlan } | null>(null);
  const [applying, setApplying] = useState(false);
  // zgłoszenie na GitHubie: krok „opcje”, a przy udostępnianiu logu – krok „podgląd” (jawne potwierdzenie przed wysyłką na mclo.gs)
  const [report, setReport] = useState<{ share: boolean; preview: { content: string; redactions: number } | null } | null>(null);
  const [reporting, setReporting] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      setData(await api.diagnoseInstance(instanceId));
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, [instanceId]);
  useEffect(() => {
    void load();
  }, [load]);

  const askAi = async () => {
    try {
      const prompt = await api.buildAiPrompt(instanceId, settings);
      await navigator.clipboard.writeText(prompt);
      toast.show(t("diag.aiCopied"));
    } catch (e) {
      toast.show(String(e), true);
    }
  };

  const openIssue = async (logUrl: string | null) => {
    await api.openUrl(await api.buildIssueUrl(instanceId, settings, logUrl));
    setReport(null);
  };
  const reportContinue = async () => {
    if (!report) return;
    setReporting(true);
    try {
      if (!report.share) return await openIssue(null);
      const files = await api.listInstanceLogs(instanceId);
      const f = files.find((l) => l.category === "crash") ?? files.find((l) => l.category === "latest");
      if (!f) throw new Error(t("diag.report.noLog"));
      const { content } = await api.readInstanceLog(f.filePath);
      setReport({ share: true, preview: await api.previewLogShare(content) });
    } catch (e) {
      toast.show(String(e), true);
    } finally {
      setReporting(false);
    }
  };
  const reportUpload = async () => {
    if (!report?.preview) return;
    setReporting(true);
    try {
      const r = await api.uploadLogToMclogs(report.preview.content);
      await openIssue(r.url);
    } catch (e) {
      toast.show(String(e), true);
    } finally {
      setReporting(false);
    }
  };

  const search = async (issue: DiagnosticIssue) => {
    if (!issue.culprit || !issue.suggestedAction) return;
    const kind = issue.suggestedAction.kind === "updateMod" ? "update" : "install";
    setWorking(issue.culprit);
    try {
      setPlan({ issue, plan: await api.findModRepair(instanceId, issue.culprit, issue.requiredVersion, kind) });
    } catch (e) {
      toast.show(String(e), true);
    } finally {
      setWorking(null);
    }
  };

  const confirm = async (c: RepairCandidate) => {
    setApplying(true);
    try {
      await api.applyModRepair(instanceId, c);
      toast.show(t("diag.repaired", { file: c.newFile }));
      setPlan(null);
      onRepaired?.();
      void load();
    } catch (e) {
      toast.show(String(e), true);
    } finally {
      setApplying(false);
    }
  };

  const actionHint = (i: DiagnosticIssue) => {
    const a = i.suggestedAction;
    if (!a || a.kind === "installMod" || a.kind === "updateMod") return null;
    return t(`diag.action.${a.kind}`, { target: a.target ?? "" });
  };

  const issues = data?.issues ?? [];
  return (
    <section className="panel pad-lg diag-panel">
      <div className="diag-head">
        <h3>
          {t("diag.title")}
        </h3>
        <div className="btn-row">
          <button className="ghost" onClick={() => void load()} disabled={loading} title={t("diag.refresh")}>
            <RefreshCw size={14} className="ic" />{t("diag.refresh")}
          </button>
          <button className="ghost" onClick={askAi} disabled={loading || !data}>
            <ClipboardCopy size={14} className="ic" />{t("diag.askAi")}<span className="badge beta">BETA</span>
          </button>
          <button className="ghost" onClick={() => setReport({ share: false, preview: null })} disabled={loading || !data}>
            <Bug size={14} className="ic" />{t("diag.report")}
          </button>
        </div>
      </div>
      {error && <p className="bad-text">{error}</p>}
      {loading && !data && <p className="muted">…</p>}
      {data && issues.length === 0 && <p className="muted">{data.hasLatest || data.crashReport || data.hsErr ? t("diag.none") : t("diag.noLogs")}</p>}
      <ul className="diag-list">
        {issues.map((i, n) => {
          const repairable = i.culprit && (i.suggestedAction?.kind === "installMod" || i.suggestedAction?.kind === "updateMod");
          return (
            <li key={`${i.category}-${i.title}-${n}`} className={`diag-item ${i.severity}`}>
              <div className="diag-item-head">
                <AlertTriangle size={15} className="ic" />
                <b>{i.title}</b>
                <span className="tag sm">{t(`diag.cat.${i.category}`)}</span>
              </div>
              <p>{i.summary}</p>
              {i.requiredVersion && <small className="muted">{t("diag.required")}: <span className="mono">{i.requiredVersion}</span></small>}
              {actionHint(i) && <small className="muted">{actionHint(i)}</small>}
              {repairable && (
                <div className="btn-row">
                  <button className="primary" disabled={working !== null} onClick={() => void search(i)}>
                    <Wrench size={14} className="ic" />
                    {working === i.culprit ? t("diag.searching") : i.suggestedAction?.kind === "updateMod" ? t("diag.fixUpdate") : t("diag.fixInstall")}
                  </button>
                </div>
              )}
              <details>
                <summary>{t("diag.snippet")}</summary>
                <pre className="diag-snippet">{i.logSnippet}</pre>
              </details>
            </li>
          );
        })}
      </ul>
      {toast.node}
      {report && (
        <Modal title={t("diag.report.title")} onClose={() => !reporting && setReport(null)}>
          {!report.preview ? (
            <>
              <p>{t("diag.report.intro")}</p>
              <label className="check">
                <input type="checkbox" checked={report.share} onChange={(e) => setReport({ share: e.target.checked, preview: null })} />
                <span>{t("diag.report.share")}</span>
              </label>
              <small className="muted">{report.share ? t("diag.report.shareHint") : t("diag.report.offline")}</small>
              <div className="btn-row">
                <button className="primary" disabled={reporting} onClick={() => void reportContinue()}>
                  <Bug size={14} className="ic" />{reporting ? "…" : report.share ? t("diag.report.next") : t("diag.report.open")}
                </button>
                <button className="ghost" disabled={reporting} onClick={() => setReport(null)}>{t("diag.cancel")}</button>
              </div>
            </>
          ) : (
            <>
              <p>{t("diag.report.previewIntro", { n: report.preview.redactions })}</p>
              <pre className="diag-snippet">{report.preview.content.slice(-4000)}</pre>
              <div className="btn-row">
                <button className="primary" disabled={reporting} onClick={() => void reportUpload()}>{reporting ? "…" : t("diag.report.upload")}</button>
                <button className="ghost" disabled={reporting} onClick={() => setReport({ share: false, preview: null })}>{t("diag.cancel")}</button>
              </div>
            </>
          )}
        </Modal>
      )}
      {plan && (
        <Modal title={t("diag.repairTitle")} onClose={() => !applying && setPlan(null)}>
          {plan.plan.candidate ? (
            <>
              <p>{t("diag.repairIntro", { mod: plan.plan.candidate.projectTitle, source: plan.plan.candidate.source })}</p>
              <p className="mono diag-change">
                {plan.plan.candidate.kind === "update"
                  ? `${plan.plan.candidate.oldVersion ?? "?"} → ${plan.plan.candidate.newVersion}`
                  : `+ ${plan.plan.candidate.newVersion}`}
              </p>
              <small className="muted">
                {plan.plan.candidate.kind === "update" ? t("diag.repairBackup", { file: plan.plan.candidate.oldFile ?? "" }) : t("diag.repairInstall", { file: plan.plan.candidate.newFile })}
              </small>
              <div className="btn-row">
                <button className="primary" disabled={applying} onClick={() => void confirm(plan.plan.candidate!)}>{applying ? "…" : t("diag.confirm")}</button>
                <button className="ghost" disabled={applying} onClick={() => setPlan(null)}>{t("diag.cancel")}</button>
              </div>
            </>
          ) : (
            <>
              <p>{t("diag.noMatch", { mod: plan.issue.culprit ?? "" })}</p>
              {plan.plan.note && <small className="muted">{plan.plan.note}</small>}
              <div className="btn-row">
                <button className="primary" onClick={() => void api.openUrl(plan.plan.manualUrl)}>
                  <ExternalLink size={14} className="ic" />{t("diag.manual")}
                </button>
              </div>
            </>
          )}
        </Modal>
      )}
    </section>
  );
}
