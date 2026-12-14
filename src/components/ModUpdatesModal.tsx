import { useEffect, useState } from "react";
import { ArrowRight, RefreshCw } from "lucide-react";
import * as api from "../api";
import type { Instance, InstanceUpdates, ModUpdate } from "../api";
import { useTranslation } from "../i18n";
import { useQueue } from "../queue";
import Modal from "./Modal";

/** Sprawdzanie i aktualizowanie modów dla jednej lub wielu instancji (aktualizacje trafiają do Task Queue). */
export default function ModUpdatesModal({
  instances,
  initialIds,
  onChanged,
  onCounts,
  onClose,
}: {
  instances: Instance[];
  /** Instancje zaznaczone na starcie (jedna = tryb instancji; kilka/wszystkie = tryb globalny). */
  initialIds: string[];
  onChanged: () => void;
  /** Liczba oczekujących aktualizacji na instancję (po sprawdzeniu i po aktualizacji). */
  onCounts?: (instanceId: string, n: number) => void;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const queue = useQueue();
  const modded = instances.filter((i) => i.loader !== "vanilla");
  const single = initialIds.length === 1;
  const [ids, setIds] = useState<string[]>(initialIds.filter((id) => modded.some((i) => i.id === id)));
  const [res, setRes] = useState<InstanceUpdates[] | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [checking, setChecking] = useState(false);
  const [queued, setQueued] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const key = (iid: string, u: ModUpdate) => `${iid}|${u.file}`;

  const check = async (list: string[]) => {
    if (list.length === 0) return;
    setChecking(true);
    setError(null);
    setQueued(false);
    try {
      const r = await api.checkModUpdates(list);
      setRes(r);
      r.forEach((x) => !x.error && onCounts?.(x.instanceId, x.updates.length));
      setPicked(new Set(r.flatMap((x) => x.updates.map((u) => key(x.instanceId, u)))));
    } catch (e) {
      setError(String(e));
    } finally {
      setChecking(false);
    }
  };

  useEffect(() => {
    if (single && ids.length === 1) void check(ids);
  }, []);

  const total = res?.reduce((n, x) => n + x.updates.length, 0) ?? 0;
  const selected = res?.reduce((n, x) => n + x.updates.filter((u) => picked.has(key(x.instanceId, u))).length, 0) ?? 0;

  const toggle = (k: string) =>
    setPicked((p) => {
      const n = new Set(p);
      if (!n.delete(k)) n.add(k);
      return n;
    });

  const updateSelected = () => {
    if (!res) return;
    for (const x of res) {
      const ups = x.updates.filter((u) => picked.has(key(x.instanceId, u)));
      if (ups.length === 0) continue;
      void queue
        .enqueue({ title: t("upd.task", { name: x.instanceName, n: ups.length }), run: () => api.applyModUpdates(x.instanceId, ups) })
        .then((r) => {
          onCounts?.(x.instanceId, x.updates.length - r.updated.length);
          onChanged();
        })
        .catch(() => onChanged());
    }
    setQueued(true);
  };

  return (
    <Modal title={t("upd.title")} onClose={onClose} wide split>
      <div className="form split">
        {!single && (
          <div className="field">
            <span>{t("upd.profiles")}</span>
            <div className="chips">
              <button className="chip" onClick={() => setIds(ids.length === modded.length ? [] : modded.map((i) => i.id))}>
                {ids.length === modded.length ? t("upd.none") : t("upd.all")}
              </button>
              {modded.map((i) => (
                <button key={i.id} className={`chip ${ids.includes(i.id) ? "on" : ""}`} onClick={() => setIds((l) => (l.includes(i.id) ? l.filter((x) => x !== i.id) : [...l, i.id]))}>
                  {i.name}
                </button>
              ))}
            </div>
            {modded.length === 0 && <small className="muted">{t("upd.noModded")}</small>}
          </div>
        )}
        <div className="btn-row">
          <button className="ghost" disabled={checking || ids.length === 0} onClick={() => check(ids)}>
            {checking ? <span className="spinner sm" /> : <RefreshCw size={15} className="ic" />}
            {t("upd.check")}
          </button>
          {res && <small className="muted">{total === 0 ? t("upd.upToDate") : t("upd.found", { n: total })}</small>}
        </div>

        {res && total > 0 && (
          <div className="missing-list">
            {res.map((x) => (
              <div key={x.instanceId}>
                {!single && x.updates.length > 0 && <div className="upd-head">{x.instanceName}</div>}
                {x.error && <div className="err">{x.instanceName}: {x.error}</div>}
                {x.updates.map((u) => (
                  <label key={key(x.instanceId, u)} className="missing-row check">
                    <input type="checkbox" checked={picked.has(key(x.instanceId, u))} onChange={() => toggle(key(x.instanceId, u))} />
                    <div className="acct-text">
                      <b>{u.name}{!u.enabled ? ` (${t("upd.disabled")})` : ""}</b>
                      <small className="muted upd-ver">
                        {u.currentVersion || u.file} <ArrowRight size={12} className="ic" /> {u.newVersion} · {u.source}
                      </small>
                    </div>
                  </label>
                ))}
              </div>
            ))}
          </div>
        )}
        {res?.some((x) => x.error) && total === 0 && res.filter((x) => x.error).map((x) => <div key={x.instanceId} className="err">{x.instanceName}: {x.error}</div>)}
        {queued && <div className="notice">{t("upd.queued")}</div>}
        {error && <div className="err">{error}</div>}
        <div className="actions">
          <button className="ghost" onClick={onClose}>{t("common.close")}</button>
          <button className="primary" disabled={selected === 0 || queued} onClick={updateSelected}>
            {t("upd.updateSelected", { n: selected })}
          </button>
        </div>
      </div>
    </Modal>
  );
}
