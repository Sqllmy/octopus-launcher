import { useEffect, useState } from "react";
import { PackageOpen } from "lucide-react";
import * as api from "../api";
import type { ExportResult, Instance } from "../api";
import { useTranslation } from "../i18n";
import { fmtSize } from "../util";
import InstIcon from "./InstIcon";
import Modal from "./Modal";

/** Eksport wybranych paczek wraz z ustawieniami do pliku `.0cto` (Beta). */
export default function Export0ctoModal({ initialId, onClose }: { initialId?: string; onClose: () => void }) {
  const { t } = useTranslation();
  const [list, setList] = useState<Instance[]>([]);
  const [sel, setSel] = useState<Set<string>>(new Set(initialId ? [initialId] : []));
  const [worlds, setWorlds] = useState(false);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [done, setDone] = useState<ExportResult | null>(null);

  useEffect(() => {
    api.listInstances().then(setList).catch((e) => setErr(String(e)));
  }, []);

  const toggle = (id: string) =>
    setSel((s) => {
      const n = new Set(s);
      if (!n.delete(id)) n.add(id);
      return n;
    });

  const run = async () => {
    setBusy(true);
    setErr(null);
    try {
      setDone(await api.export0cto([...sel], worlds));
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Modal title={t("octo.title")} onClose={onClose} split>
      <p className="muted small">
        <span className="badge beta">BETA</span> {t("octo.desc")}
      </p>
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
          <label className="check">
            <input type="checkbox" checked={worlds} onChange={(e) => setWorlds(e.target.checked)} />
            {t("octo.worlds")}
          </label>
          <small className="muted">{t("octo.contents")}</small>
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
          <button className="primary" disabled={busy || sel.size === 0} onClick={run}>
            {busy ? <span className="spinner sm" /> : <PackageOpen size={15} className="ic" />}
            {busy ? t("octo.exporting") : t("octo.export", { n: sel.size })}
          </button>
        )}
        <button className="ghost" onClick={onClose}>{t("common.close")}</button>
      </div>
    </Modal>
  );
}
