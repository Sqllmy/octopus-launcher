import { useEffect, useMemo, useState } from "react";
import { FileArchive, Folder, FileText, PackageOpen, ShieldAlert, ShieldCheck } from "lucide-react";
import * as api from "../api";
import type { ArchiveReport, ExportFile, ExportItem, ExportResult, Instance } from "../api";
import { useTranslation } from "../i18n";
import { fmtSize } from "../util";
import InstIcon from "./InstIcon";
import Modal from "./Modal";

/** Panel `.0cto` (Beta): wybór instancji i elementów do eksportu oraz podgląd archiwów `.zip` / `.0cto`. */
export default function Export0ctoModal({ initialId, onClose }: { initialId?: string; onClose: () => void }) {
  const { t } = useTranslation();
  const [tab, setTab] = useState<"export" | "open">("export");
  return (
    <Modal title={t("octo.title")} onClose={onClose} split wide>
      <p className="muted small">
        <span className="badge beta">BETA</span> {t("octo.desc")}
      </p>
      <div className="seg" role="tablist">
        <button role="tab" aria-selected={tab === "export"} className={tab === "export" ? "on" : ""} onClick={() => setTab("export")}>{t("octo.tabExport")}</button>
        <button role="tab" aria-selected={tab === "open"} className={tab === "open" ? "on" : ""} onClick={() => setTab("open")}>{t("octo.tabOpen")}</button>
      </div>
      {tab === "export" ? <ExportTab initialId={initialId} onClose={onClose} /> : <InspectTab onClose={onClose} />}
    </Modal>
  );
}

function ExportTab({ initialId, onClose }: { initialId?: string; onClose: () => void }) {
  const { t } = useTranslation();
  const [list, setList] = useState<Instance[]>([]);
  const [sel, setSel] = useState<Set<string>>(new Set(initialId ? [initialId] : []));
  const [items, setItems] = useState<ExportItem[]>([]);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [done, setDone] = useState<ExportResult | null>(null);

  useEffect(() => {
    api.listInstances().then(setList).catch((e) => setErr(String(e)));
  }, []);

  // plan eksportu odświeża się przy zmianie wybranych instancji; zaznaczenie domyślne = wszystko oprócz światów
  const selKey = [...sel].sort().join("|");
  useEffect(() => {
    let off = false;
    if (sel.size === 0) {
      setItems([]);
      return;
    }
    api
      .plan0cto([...sel])
      .then((p) => {
        if (off) return;
        setItems(p);
        setPicked((cur) => (cur.size === 0 ? new Set(p.filter((i) => i.defaultOn).map((i) => i.name)) : new Set([...cur].filter((n) => p.some((i) => i.name === n)))));
      })
      .catch((e) => !off && setErr(String(e)));
    return () => {
      off = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [selKey]);

  const toggle = (id: string) =>
    setSel((s) => {
      const n = new Set(s);
      if (!n.delete(id)) n.add(id);
      return n;
    });
  const togglePick = (name: string) =>
    setPicked((s) => {
      const n = new Set(s);
      if (!n.delete(name)) n.add(name);
      return n;
    });
  const chosen = useMemo(() => items.filter((i) => picked.has(i.name)), [items, picked]);
  const estimate = chosen.reduce((n, i) => n + i.size, 0);

  const run = async () => {
    setBusy(true);
    setErr(null);
    try {
      setDone(await api.export0cto([...sel], chosen.map((i) => i.name)));
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <>
      {!done && (
        <>
          <div className="octo-list">
            {list.map((i) => (
              <label key={i.id} className="check octo-row">
                <input type="checkbox" checked={sel.has(i.id)} onChange={() => toggle(i.id)} />
                <InstIcon inst={i} size={28} radius={8} />
                <span className="octo-name" title={i.name}>{i.name}</span>
                <small className="muted">{i.mcVersion} · {i.loader}</small>
              </label>
            ))}
          </div>
          {items.length > 0 && (
            <>
              <h4 className="octo-h">{t("octo.items")}</h4>
              <div className="octo-list">
                {items.map((i) => (
                  <label key={i.name} className="check octo-row">
                    <input type="checkbox" checked={picked.has(i.name)} onChange={() => togglePick(i.name)} />
                    {i.isDir ? <Folder size={16} /> : <FileText size={16} />}
                    <span className="octo-name mono">{i.name}{i.isDir ? "/" : ""}</span>
                    <small className="muted">{i.isDir ? `${t("octo.files", { n: i.files })} · ` : ""}{fmtSize(i.size)}</small>
                  </label>
                ))}
              </div>
              <small className="muted">{t("octo.estimate", { size: fmtSize(estimate) })} · {t("octo.excluded")}</small>
            </>
          )}
        </>
      )}
      {done && (
        <div className="notice">
          <b>{t("octo.done", { n: done.instances })}</b>
          <div className="mono small">{done.path}</div>
          <small className="muted">{t("octo.doneInfo", { files: done.files, size: fmtSize(done.size) })}</small>
        </div>
      )}
      {err && <div className="err small">{err}</div>}
      <div className="btn-row">
        {done ? (
          <button className="primary" onClick={() => api.revealInFileManager(done.path).catch(() => {})}>{t("octo.reveal")}</button>
        ) : (
          <button className="primary" disabled={busy || sel.size === 0 || chosen.length === 0} onClick={run}>
            {busy ? <span className="spinner sm" /> : <PackageOpen size={15} className="ic" />}
            {busy ? t("octo.exporting") : t("octo.export", { n: sel.size })}
          </button>
        )}
        <button className="ghost" onClick={onClose}>{t("common.close")}</button>
      </div>
    </>
  );
}

function InspectTab({ onClose }: { onClose: () => void }) {
  const { t } = useTranslation();
  const [files, setFiles] = useState<ExportFile[]>([]);
  const [path, setPath] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [rep, setRep] = useState<ArchiveReport | null>(null);

  useEffect(() => {
    api.listExports().then(setFiles).catch(() => {});
  }, []);

  const open = async (p: string) => {
    setBusy(true);
    setErr(null);
    setRep(null);
    try {
      setRep(await api.inspectArchive(p.trim()));
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <>
      <div className="field">
        <span>{t("octo.archivePath")}</span>
        <div className="jvm-raw">
          <input spellCheck={false} placeholder="/home/…/paczka.0cto" value={path} onChange={(e) => setPath(e.target.value)} onKeyDown={(e) => e.key === "Enter" && path.trim() && void open(path)} />
          <button className="primary sm" disabled={busy || !path.trim()} onClick={() => void open(path)}>
            {busy ? <span className="spinner sm" /> : <FileArchive size={14} className="ic" />}{t("octo.inspect")}
          </button>
        </div>
        <small className="muted">{t("octo.inspectHint")}</small>
      </div>
      {files.length > 0 && !rep && (
        <div className="octo-list">
          {files.map((f) => (
            <button key={f.path} className="ghost octo-row" onClick={() => { setPath(f.path); void open(f.path); }}>
              <FileArchive size={16} />
              <span className="octo-name" title={f.path}>{f.name}</span>
              <small className="muted">{fmtSize(f.size)}</small>
            </button>
          ))}
        </div>
      )}
      {err && <div className="err small">{err}</div>}
      {rep && (
        <div className="octo-report">
          <div className={`notice ${rep.safe ? "" : "err"}`}>
            {rep.safe ? <ShieldCheck size={15} className="ic" /> : <ShieldAlert size={15} className="ic" />}
            <b>{rep.safe ? t("octo.safe") : t("octo.unsafe")}</b>
            <div className="small muted">{t("octo.reportInfo", { n: rep.entriesTotal, size: fmtSize(rep.uncompressedTotal), packed: fmtSize(rep.archiveSize) })}</div>
          </div>
          {rep.issues.length > 0 && (
            <ul className="jvm-warns">
              {rep.issues.map((i, k) => (
                <li key={k}><ShieldAlert size={14} className="ic" /><span>{t(`octo.issue.${i.code}`)}{i.path ? <code> {i.path}</code> : null}</span></li>
              ))}
            </ul>
          )}
          {rep.manifest && (
            <div className="small">
              <b>{t("octo.manifest")}</b>: {t("octo.manifestInfo", { v: rep.manifest.formatVersion, launcher: rep.manifest.launcherVersion || "?" })}
              {rep.manifest.includesWorlds ? ` · ${t("octo.withWorlds")}` : ""}
              <ul>{rep.manifest.instances.map((i, k) => <li key={k}>{i.name} — {i.mcVersion} {i.loader} · {t("octo.files", { n: i.files })}</li>)}</ul>
            </div>
          )}
          <div className="octo-list">
            {rep.entries.map((e, k) => (
              <div key={k} className="octo-row">
                {e.isDir ? <Folder size={14} /> : <FileText size={14} />}
                <span className="octo-name mono" title={e.path}>{e.path}</span>
                <small className="muted">{e.isDir ? "" : fmtSize(e.size)}</small>
              </div>
            ))}
          </div>
          {rep.entriesTotal > rep.entries.length && <small className="muted">{t("octo.more", { n: rep.entriesTotal - rep.entries.length })}</small>}
        </div>
      )}
      <div className="btn-row">
        <button className="ghost" onClick={onClose}>{t("common.close")}</button>
      </div>
    </>
  );
}
