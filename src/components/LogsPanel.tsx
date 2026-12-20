import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AlertTriangle, Copy, Stethoscope, X, FileText, FolderOpen, Search, Share2 } from "lucide-react";
import * as api from "../api";
import type { DiagnosticIssue, LogContent, LogFile } from "../api";
import { useTranslation } from "../i18n";
import { fmtSize } from "../util";
import Modal from "./Modal";
import { useToast } from "./mediaCommon";

type Level = "FATAL" | "ERROR" | "WARN" | "INFO" | "DEBUG" | "TRACE";
type Filter = "all" | "info" | "warn" | "error";

const ROW = 19;
const OVERSCAN = 25;
const LEVEL_RE = /[/[ ](FATAL|ERROR|WARN|INFO|DEBUG|TRACE)[\]/: ]/;

/** Poziom wpisu z nagłówka linii; linie bez poziomu (stacktrace) dziedziczą poziom poprzedniej. */
function parseLevels(lines: string[]): (Level | null)[] {
  let cur: Level | null = null;
  return lines.map((l) => {
    const m = LEVEL_RE.exec(l.slice(0, 90));
    if (m) cur = m[1] as Level;
    return cur;
  });
}

const passes = (lv: Level | null, f: Filter, problems: boolean) => {
  if (problems) return lv === "WARN" || lv === "ERROR" || lv === "FATAL";
  if (f === "all") return true;
  if (f === "info") return lv === "INFO" || lv === "DEBUG" || lv === "TRACE";
  if (f === "warn") return lv === "WARN";
  return lv === "ERROR" || lv === "FATAL";
};

function Highlight({ text, q }: { text: string; q: string }) {
  if (!q) return <>{text}</>;
  const lower = text.toLowerCase();
  const out: React.ReactNode[] = [];
  let i = 0;
  for (let at = lower.indexOf(q); at >= 0; at = lower.indexOf(q, i)) {
    if (at > i) out.push(text.slice(i, at));
    out.push(<mark key={at}>{text.slice(at, at + q.length)}</mark>);
    i = at + q.length;
  }
  out.push(text.slice(i));
  return <>{out}</>;
}

/** Wirtualizowana lista linii – renderuje tylko widoczne wiersze, więc 50 tys. linii nie obciąża UI. */
function LogLines({ lines, levels, indices, q, stickBottom, jump }: { lines: string[]; levels: (Level | null)[]; indices: number[]; q: string; stickBottom: boolean; jump: { line: number; n: number } | null }) {
  const ref = useRef<HTMLDivElement>(null);
  const [top, setTop] = useState(0);
  const [height, setHeight] = useState(400);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setHeight(el.clientHeight));
    ro.observe(el);
    setHeight(el.clientHeight);
    return () => ro.disconnect();
  }, []);

  // po wczytaniu pliku: początek raportu awarii albo koniec zwykłego logu
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    el.scrollTop = stickBottom ? el.scrollHeight : 0;
    setTop(el.scrollTop);
  }, [lines, stickBottom]);

  const handled = useRef(0);
  useEffect(() => {
    const el = ref.current;
    if (!el || !jump || handled.current === jump.n) return;
    const pos = indices.indexOf(jump.line);
    if (pos < 0) return; // filtry jeszcze się aktualizują
    handled.current = jump.n;
    el.scrollTop = Math.max(0, (pos - 3) * ROW);
    setTop(el.scrollTop);
  }, [jump, indices]);

  const start = Math.max(0, Math.floor(top / ROW) - OVERSCAN);
  const end = Math.min(indices.length, Math.ceil((top + height) / ROW) + OVERSCAN);
  const width = String(lines.length).length;
  return (
    <div className="log-lines" ref={ref} onScroll={(e) => setTop(e.currentTarget.scrollTop)} tabIndex={0}>
      <div style={{ height: indices.length * ROW, position: "relative", minWidth: "max-content" }}>
        {indices.slice(start, end).map((li, k) => (
          <div key={li} className={`log-row lv-${(levels[li] ?? "none").toLowerCase()} ${jump?.line === li ? "hot" : ""}`} style={{ top: (start + k) * ROW, height: ROW }}>
            <span className="log-no" style={{ width: `${width + 1}ch` }}>{li + 1}</span>
            <span className="log-text"><Highlight text={lines[li]} q={q} /></span>
          </div>
        ))}
      </div>
    </div>
  );
}

/** Przeglądarka logów i raportów awarii: jednego profilu (`instanceId`) albo wszystkich (`null`). */
export default function LogsPanel({ instanceId }: { instanceId: string | null }) {
  const { t, lang } = useTranslation();
  const [files, setFiles] = useState<LogFile[]>([]);
  const [loadingList, setLoadingList] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [sel, setSel] = useState<LogFile | null>(null);
  const [log, setLog] = useState<LogContent | null>(null);
  const [loadingLog, setLoadingLog] = useState(false);
  const [filter, setFilter] = useState<Filter>("all");
  const [problems, setProblems] = useState(false);
  const [query, setQuery] = useState("");
  const [preview, setPreview] = useState<{ content: string; redactions: number } | null>(null);
  const [sharing, setSharing] = useState(false);
  const toast = useToast();
  const [issues, setIssues] = useState<DiagnosticIssue[] | null>(null);
  const [analyzing, setAnalyzing] = useState(false);
  const [jump, setJump] = useState<{ line: number; n: number } | null>(null);

  const loadList = useCallback(async () => {
    setLoadingList(true);
    setError(null);
    try {
      const l = await api.listInstanceLogs(instanceId);
      setFiles(l);
      setSel((cur) => l.find((f) => f.filePath === cur?.filePath) ?? l.find((f) => f.category === "crash") ?? l.find((f) => f.category === "latest") ?? l[0] ?? null);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoadingList(false);
    }
  }, [instanceId]);
  useEffect(() => {
    void loadList();
  }, [loadList]);

  useEffect(() => {
    setLog(null);
    setPreview(null);
    setIssues(null);
    setJump(null);
    setFilter("all");
    setProblems(false);
    if (!sel) return;
    let off = false;
    setLoadingLog(true);
    api
      .readInstanceLog(sel.filePath)
      .then((c) => !off && setLog(c))
      .catch((e) => !off && setError(String(e)))
      .finally(() => !off && setLoadingLog(false));
    return () => {
      off = true;
    };
  }, [sel]);

  const lines = useMemo(() => (log ? log.content.replace(/\r\n?/g, "\n").replace(/\n$/, "").split("\n") : []), [log]);
  const levels = useMemo(() => parseLevels(lines), [lines]);
  const hasLevels = sel?.category !== "crash" && levels.some(Boolean);
  const q = query.trim().toLowerCase();
  const indices = useMemo(() => {
    const out: number[] = [];
    for (let i = 0; i < lines.length; i++) {
      if (hasLevels && !passes(levels[i], filter, problems)) continue;
      if (q && !lines[i].toLowerCase().includes(q)) continue;
      out.push(i);
    }
    return out;
  }, [lines, levels, filter, problems, q, hasLevels]);

  const fail = (e: unknown) => toast.show(String(e), true);
  const copyLog = () => log && navigator.clipboard.writeText(log.content).then(() => toast.show(t("logs.copied"))).catch(fail);
  // krok 1: podgląd tego, co faktycznie zostanie wysłane (po zamaskowaniu danych osobistych)
  const share = async () => {
    if (!log) return;
    try {
      setPreview(await api.previewLogShare(log.content));
    } catch (e) {
      fail(e);
    }
  };
  // krok 2: wysyłka po potwierdzeniu w oknie podglądu
  const upload = async () => {
    if (!preview) return;
    const text = preview.content;
    setPreview(null);
    setSharing(true);
    try {
      const r = await api.uploadLogToMclogs(text);
      await navigator.clipboard.writeText(r.url).catch(() => {});
      toast.show(t("logs.shared", { url: r.url }));
    } catch (e) {
      fail(e);
    } finally {
      setSharing(false);
    }
  };

  const analyze = async () => {
    if (!log || !sel) return;
    setAnalyzing(true);
    try {
      setIssues(await api.analyzeLog(log.content, sel.filename, sel.instanceId || null));
    } catch (e) {
      fail(e);
    } finally {
      setAnalyzing(false);
    }
  };
  const jumpTo = (anchor: string) => {
    if (!anchor) return;
    const line = lines.findIndex((l) => l.trimEnd() === anchor || l.includes(anchor));
    if (line < 0) return toast.show(t("logs.analyze.notFound"), true);
    setQuery("");
    setProblems(false);
    setFilter("all");
    setJump({ line, n: Date.now() });
  };

  const crashes = files.filter((f) => f.category === "crash");
  const games = files.filter((f) => f.category !== "crash");
  const when = (u: number) => new Date(u * 1000).toLocaleString(lang, { dateStyle: "short", timeStyle: "short" });
  const group = (title: string, list: LogFile[], warn = false) =>
    list.length > 0 && (
      <div className="log-group">
        <h4>{warn && <AlertTriangle size={13} />}{title}<span className="rm-count">{list.length}</span></h4>
        {list.map((f) => (
          <button key={f.filePath} className={`log-item ${sel?.filePath === f.filePath ? "on" : ""} ${warn ? "crash" : ""}`} onClick={() => setSel(f)}>
            <span className="log-item-name" title={f.filename}>{f.filename}</span>
            <span className="log-item-meta">
              {!instanceId && <span className="tag sm">{f.instanceName}</span>}
              <span>{when(f.modifiedAt)}</span>
              <span>{fmtSize(f.sizeBytes)}</span>
            </span>
          </button>
        ))}
      </div>
    );

  return (
    <div className="media-panel">
      {error && <div className="err">{error}</div>}
      {loadingList && files.length === 0 && <div className="muted"><span className="spinner sm" /> {t("common.loading")}</div>}
      {!loadingList && !error && files.length === 0 && (
        <div className="media-empty"><FileText size={28} /><span>{t("logs.empty")}</span></div>
      )}
      {files.length > 0 && (
        <div className="logs-layout">
          <aside className="log-list panel">
            {group(t("logs.crashes"), crashes, true)}
            {group(t("logs.games"), games)}
          </aside>

          <section className="log-viewer panel">
            {!sel ? (
              <div className="media-empty"><span>{t("logs.select")}</span></div>
            ) : (
              <>
                {log && log.suspectedMods.length > 0 && (
                  <div className="log-alert" role="alert">
                    <AlertTriangle size={16} />
                    <div>
                      <b>{t("logs.suspected")}</b>
                      <span>{log.suspectedMods.join(" · ")}</span>
                    </div>
                  </div>
                )}
                <div className="log-toolbar">
                  {hasLevels && (
                    <div className="seg">
                      {(["all", "info", "warn", "error"] as Filter[]).map((f) => (
                        <button key={f} className={!problems && filter === f ? "on" : ""} onClick={() => { setProblems(false); setFilter(f); }}>
                          {t(`logs.level.${f}`)}
                        </button>
                      ))}
                    </div>
                  )}
                  <label className="media-search">
                    <Search size={15} />
                    <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder={t("logs.search")} spellCheck={false} />
                  </label>
                  {hasLevels && (
                    <label className="check">
                      <input type="checkbox" checked={problems} onChange={(e) => setProblems(e.target.checked)} />
                      {t("logs.problemsOnly")}
                    </label>
                  )}
                  <span className="spacer" />
                  <button className="ghost sm" disabled={!log || analyzing} onClick={() => void analyze()} title={t("logs.analyze.hint")}>
                    {analyzing ? <span className="spinner sm" /> : <Stethoscope size={14} className="ic" />}
                    {t("logs.analyze")}
                  </button>
                  <button className="ghost sm" disabled={!log} onClick={copyLog}><Copy size={14} className="ic" />{t("logs.copy")}</button>
                  <button className="ghost sm" onClick={() => api.revealInFileManager(sel.filePath).catch(fail)}><FolderOpen size={14} className="ic" />{t("logs.openFile")}</button>
                  <button className="ghost sm" disabled={!log || sharing} onClick={() => void share()} title={t("logs.shareHint")}>
                    {sharing ? <span className="spinner sm" /> : <Share2 size={14} className="ic" />}
                    {sharing ? t("logs.sharing") : t("logs.share")}
                  </button>
                </div>
                {issues && (
                  <div className="log-analysis" role="status">
                    <div className="log-analysis-head">
                      <b>{issues.length === 0 ? t("logs.analyze.none") : t("logs.analyze.summary", { errors: issues.filter((i) => i.severity === "error").length, warnings: issues.filter((i) => i.severity === "warning").length })}</b>
                      <button className="icon-btn" onClick={() => setIssues(null)} aria-label={t("common.close")} title={t("common.close")}><X size={14} /></button>
                    </div>
                    {issues.slice(0, 6).map((i, n) => (
                      <div key={n} className={`log-analysis-item ${i.severity}`}>
                        <AlertTriangle size={13} className="ic" />
                        <span className="log-analysis-text"><b>{i.title}</b>{i.culprit && <span className="tag sm">{i.culprit}</span>}<small className="muted">{i.summary}</small></span>
                        {i.anchor && <button className="ghost sm" onClick={() => jumpTo(i.anchor)}>{t("logs.analyze.jump")}</button>}
                      </div>
                    ))}
                  </div>
                )}
                {log?.truncated && <small className="muted log-note">{t("logs.truncated")}</small>}
                {loadingLog && <div className="muted log-note"><span className="spinner sm" /> {t("common.loading")}</div>}
                {log && (
                  indices.length === 0 ? (
                    <div className="media-empty"><span>{t("logs.noLines")}</span></div>
                  ) : (
                    <LogLines lines={lines} levels={levels} indices={indices} q={q} stickBottom={sel.category !== "crash"} jump={jump} />
                  )
                )}
                {log && <small className="muted log-note log-foot">{t("logs.lines", { shown: indices.length, total: lines.length })} · {sel.filename}</small>}
              </>
            )}
          </section>
        </div>
      )}
      {preview && (
        <Modal title={t("logs.previewTitle")} onClose={() => setPreview(null)} wide>
          <p className="muted">{t("logs.shareHint")}</p>
          <p>{t("logs.previewNote", { n: preview.redactions })}</p>
          <pre className="log-preview">{preview.content.split("\n").slice(-60).join("\n")}</pre>
          <div className="btn-row">
            <button className="ghost" onClick={() => setPreview(null)}>{t("common.cancel")}</button>
            <button className="primary" onClick={() => void upload()}>{t("logs.shareConfirm")}</button>
          </div>
        </Modal>
      )}
      {toast.node}
    </div>
  );
}
