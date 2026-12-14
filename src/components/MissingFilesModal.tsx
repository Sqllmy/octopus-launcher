import { useEffect, useState } from "react";
import { CheckCircle2, Download } from "lucide-react";
import * as api from "../api";
import type { MissingFile } from "../api";
import { useTranslation } from "../i18n";
import Modal from "./Modal";

/** Lista modów zablokowanych przez autorów; wykrywa pobrane pliki w katalogu Pobrane co 3 s. */
export default function MissingFilesModal({
  instanceId,
  name,
  initial,
  onClose,
}: {
  instanceId: string;
  name: string;
  initial: MissingFile[];
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const [list, setList] = useState(initial);
  const total = initial.length;
  const [busy, setBusy] = useState<null | "modrinth" | "curseforge">(null);
  const [note, setNote] = useState<string | null>(null);

  const fill = async (source: "modrinth" | "curseforge") => {
    setBusy(source);
    setNote(null);
    try {
      const left = await (source === "modrinth" ? api.missingFromModrinth(instanceId) : api.missingFromCurseforge(instanceId));
      setNote(t(source === "modrinth" ? "missing.modrinthResult" : "missing.curseforgeResult", { found: list.length - left.length, left: left.length }));
      setList(left);
    } catch (e) {
      setNote(String(e));
    } finally {
      setBusy(null);
    }
  };
  // główne źródło fallbacku = to, z którego paczka NIE pochodzi
  const fromModrinthPack = list.length > 0 && list.every((m) => m.origin === "modrinth");
  const order: Array<"modrinth" | "curseforge"> = fromModrinthPack ? ["curseforge", "modrinth"] : ["modrinth", "curseforge"];

  useEffect(() => {
    const tm = setInterval(() => {
      api.missingFiles(instanceId, true).then(setList).catch(() => {});
    }, 3000);
    return () => clearInterval(tm);
  }, [instanceId]);

  return (
    <Modal title={t("missing.title")} onClose={onClose} wide>
      <div className="form">
        <p className="muted">{t("missing.intro", { name })}</p>
        <div className="missing-progress">
          {t("missing.progress", { done: total - list.length, total })}
          <div className="bar">
            <i style={{ width: `${total ? ((total - list.length) / total) * 100 : 100}%` }} />
          </div>
        </div>
        {list.length > 0 && (
          <div className="btn-row">
            {order.map((src, i) => (
              <button key={src} className={i === 0 ? "primary" : "ghost"} disabled={busy !== null} onClick={() => fill(src)}>
                {busy === src ? <span className="spinner sm" /> : <><Download size={15} className="ic" />{t(src === "modrinth" ? "missing.fromModrinth" : "missing.fromCurseforge")}</>}
              </button>
            ))}
          </div>
        )}
        {note && <div className="notice">{note}</div>}
        {list.length === 0 ? (
          <div className="notice"><CheckCircle2 size={16} className="ic" />{t("missing.allDone")}</div>
        ) : (
          <div className="missing-list">
            {list.map((m) => (
              <div key={m.fileId} className="missing-row">
                <div className="acct-text">
                  <b>{m.modName}</b>
                  <small className="mono muted">{m.fileName}</small>
                </div>
                <button className="primary sm" onClick={() => api.openUrl(m.url)}>
                  {t("missing.download")}
                </button>
              </div>
            ))}
          </div>
        )}
        <small className="muted">{t("missing.hint")}</small>
        <div className="actions">
          <button className="ghost" onClick={onClose}>
            {t("common.close")}
          </button>
        </div>
      </div>
    </Modal>
  );
}
