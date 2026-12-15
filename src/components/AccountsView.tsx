import { useEffect, useRef, useState } from "react";
import { Check, Circle, History, Plus, RefreshCw, Trash2, Upload, X } from "lucide-react";
import { listen } from "@tauri-apps/api/event";
import * as api from "../api";
import type { AccountView, DeviceCode, MsLogin, SkinItem } from "../api";
import { useTranslation } from "../i18n";
import { useAccountSkin } from "../useAccountSkin";
import ProfileModal from "./ProfileModal";
import SkinHead from "./SkinHead";
import SkinViewer, { type Anim } from "./SkinViewer";

type Wait = null | "browser" | "device";
type Model = "classic" | "slim";

function readFile(f: File): Promise<string> {
  return new Promise((res, rej) => {
    const r = new FileReader();
    r.onload = () => res(String(r.result));
    r.onerror = () => rej(new Error("read"));
    r.readAsDataURL(f);
  });
}

export default function AccountsView({ accounts, onAccounts }: { accounts: AccountView[]; onAccounts: (a: AccountView[]) => void }) {
  const { t } = useTranslation();
  const [sel, setSel] = useState<string | null>(accounts.find((a) => a.active)?.id ?? accounts[0]?.id ?? null);
  const [adding, setAdding] = useState(false);
  const [nick, setNick] = useState("");
  const [wait, setWait] = useState<Wait>(null);
  const [code, setCode] = useState<DeviceCode | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [toast, setToast] = useState<{ ok: boolean; text: string } | null>(null);
  const [flash, setFlash] = useState<string | null>(null); // krótki stan „zrobione” na przycisku
  const [histFor, setHistFor] = useState<AccountView | null>(null);
  const [dragging, setDragging] = useState(false);
  const [modelOverride, setModelOverride] = useState<Model | null>(null);
  const [showCape, setShowCape] = useState(true);
  const libRef = useRef<HTMLElement>(null);
  const [busy, setBusy] = useState(false);

  const [library, setLibrary] = useState<SkinItem[]>([]);
  const [previewId, setPreviewId] = useState<string | null>(null); // skin z biblioteki w podglądzie
  const [anim, setAnim] = useState<Anim>("walk");
  const [refreshNonce, setRefreshNonce] = useState(0);
  const fileRef = useRef<HTMLInputElement>(null);

  const account = accounts.find((a) => a.id === sel) ?? null;
  const preview = library.find((s) => s.id === previewId) ?? null;

  const reload = async (keepSel?: string) => {
    const l = await api.accountsList();
    onAccounts(l);
    if (keepSel) setSel(keepSel);
  };

  useEffect(() => {
    api.skinLibrary().then(setLibrary).catch(() => {});
  }, []);

  useEffect(() => {
    const un = listen<MsLogin>("ms-login", async (e) => {
      setWait(null);
      setCode(null);
      if (e.payload.ok) {
        setError(null);
        setAdding(false);
        const l = await api.accountsList();
        onAccounts(l);
        setSel(l.find((a) => a.uuid === e.payload.uuid)?.id ?? l[0]?.id ?? null);
      } else {
        setError(e.payload.error ?? t("account.loginFailed"));
      }
    });
    return () => {
      un.then((f) => f());
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const tex = useAccountSkin(account, refreshNonce);

  const say = (ok: boolean, text: string) => setToast({ ok, text });
  const done = (key: string) => {
    setFlash(key);
    window.setTimeout(() => setFlash((f) => (f === key ? null : f)), 2200);
  };
  useEffect(() => {
    if (!toast) return;
    const id = window.setTimeout(() => setToast(null), 4500);
    return () => window.clearTimeout(id);
  }, [toast]);
  useEffect(() => setModelOverride(null), [sel, previewId]);

  const run = async (fn: () => Promise<void>) => {
    setBusy(true);
    try {
      await fn();
    } catch (e) {
      say(false, String(e));
    } finally {
      setBusy(false);
    }
  };

  const beginBrowser = async () => {
    setError(null);
    setWait("browser");
    try {
      await api.msBeginBrowser();
    } catch (e) {
      setError(String(e));
      setWait(null);
    }
  };
  const beginDevice = async () => {
    setError(null);
    setWait("device");
    try {
      const dc = await api.msBegin();
      setCode(dc);
      api.openUrl(dc.verification_uri).catch(() => {});
    } catch (e) {
      setError(String(e));
      setWait(null);
    }
  };
  const cancel = () => {
    api.msCancel().catch(() => {});
    setWait(null);
    setCode(null);
  };

  const addOffline = () =>
    run(async () => {
      const a = await api.accountAddOffline(nick);
      setNick("");
      setAdding(false);
      await reload(a.id);
    });

  const addSkin = async (f: File) =>
    run(async () => {
      const data = await readFile(f);
      const item = await api.skinAdd(f.name.replace(/\.png$/i, ""), "classic", data);
      setLibrary((l) => [...l, item]);
      setPreviewId(item.id);
    });
  const addSkinPath = (path: string) =>
    run(async () => {
      const item = await api.skinAddPath(path);
      setLibrary((l) => [...l, item]);
      setPreviewId(item.id);
    });

  // przeciąganie plików .png na kartę biblioteki (zdarzenia okna Tauri) + zapasowo DOM
  useEffect(() => {
    const inside = (pos?: { x: number; y: number }) => {
      const r = libRef.current?.getBoundingClientRect();
      if (!r || !pos) return false;
      const d = window.devicePixelRatio || 1;
      const x = pos.x / d, y = pos.y / d;
      return x >= r.left && x <= r.right && y >= r.top && y <= r.bottom;
    };
    const offs = [
      listen<{ position?: { x: number; y: number } }>("tauri://drag-over", (e) => setDragging(inside(e.payload.position))),
      listen("tauri://drag-leave", () => setDragging(false)),
      listen<{ paths: string[]; position?: { x: number; y: number } }>("tauri://drag-drop", (e) => {
        setDragging(false);
        if (!inside(e.payload.position)) return;
        const pngs = (e.payload.paths ?? []).filter((p) => /\.png$/i.test(p));
        if (pngs.length === 0) return say(false, t("skins.onlyPng"));
        pngs.slice(0, 10).forEach((p) => addSkinPath(p));
      }),
    ];
    return () => offs.forEach((o) => o.then((f) => f()));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const patchSkin = (id: string, name: string, model: Model) => {
    setLibrary((l) => l.map((s) => (s.id === id ? { ...s, name, model } : s)));
    api.skinUpdate(id, name, model).catch(() => {});
  };

  const shownSkin = preview ? preview.dataUrl : tex.data;
  const baseModel: Model = preview ? preview.model : (tex.variant ?? account?.skinVariant ?? "classic");
  const shownModel: Model = modelOverride ?? baseModel;
  const shownCape = preview || !showCape ? null : tex.cape;
  const loadingSkin = !preview && tex.status === "loading";
  const setModel = (m: Model) => {
    if (preview) patchSkin(preview.id, preview.name, m);
    else setModelOverride(m === baseModel ? null : m);
  };
  const canApply = account?.kind === "microsoft";

  return (
    <div className="page accounts-page">
      <div className="section-head">
        <div>
          <h1>{t("accounts.title")}</h1>
          <span className="muted">{t("accounts.subtitle")}</span>
        </div>
        <button className="primary" onClick={() => { setAdding((a) => !a); setError(null); }}>
          <Plus size={15} className="ic" />{t("accounts.add")}
        </button>
      </div>

      {adding && (
        <section className="panel pad-lg add-account">
          <h3>{t("accounts.add")}</h3>
          {error && <div className="err">{error}</div>}
          <div className="add-cols">
            <div className="form">
              <b>Microsoft</b>
              {wait === "browser" && (
                <div className="device">
                  <span className="spinner" />
                  <span className="muted">{t("account.browserWaiting")}</span>
                  <button className="ghost" onClick={cancel}>{t("common.cancel")}</button>
                </div>
              )}
              {code && (
                <div className="device">
                  <span className="muted">{t("account.deviceEnter")}</span>
                  <div className="device-code">{code.user_code}</div>
                  <button className="primary" onClick={() => api.openUrl(code.verification_uri)}>
                    {t("account.open", { host: code.verification_uri.replace("https://", "") })}
                  </button>
                  <span className="muted small"><span className="spinner sm" /> {t("account.deviceWaiting")}</span>
                  <button className="ghost" onClick={cancel}>{t("common.cancel")}</button>
                </div>
              )}
              {!wait && (
                <div className="login-methods">
                  <button className="primary" onClick={beginBrowser}>{t("account.loginBrowser")}</button>
                  <button className="ghost" onClick={beginDevice}>{t("account.loginDevice")}</button>
                </div>
              )}
            </div>
            <div className="form">
              <b>{t("account.offline")}</b>
              <label className="field">
                <span>{t("account.nick")}</span>
                <input value={nick} maxLength={16} spellCheck={false} onChange={(e) => setNick(e.target.value)} onKeyDown={(e) => e.key === "Enter" && /^[A-Za-z0-9_]{3,16}$/.test(nick) && addOffline()} />
              </label>
              <button className="primary" disabled={busy || !/^[A-Za-z0-9_]{3,16}$/.test(nick)} onClick={addOffline}>
                {t("accounts.addOffline")}
              </button>
            </div>
          </div>
        </section>
      )}

      <div className="acc-grid">
        <div className="acc-left">
          <section className="panel pad-lg acc-card">
            <div className="section-head tight">
              <h3>{t("accounts.list")} ({accounts.length})</h3>
              {account?.kind === "microsoft" && (
                <button
                  className={`ghost sm ${flash === "refresh" ? "flash-ok" : ""}`}
                  disabled={busy}
                  onClick={() => run(async () => { await api.accountRefresh(account.id); await reload(account.id); setRefreshNonce((n) => n + 1); done("refresh"); })}
                >
                  {flash === "refresh" ? <><Check size={14} className="ic" />{t("accounts.refreshedShort")}</> : <><RefreshCw size={14} className={`ic ${busy ? "spin-ic" : ""}`} />{t("accounts.refresh")}</>}
                </button>
              )}
            </div>
            {accounts.length === 0 && <p className="muted">{t("accounts.empty")}</p>}
            <div className="acct-list">
              {accounts.map((a) => (
                <div key={a.id} className={`acct-row ${sel === a.id ? "sel" : ""}`} onClick={() => { setSel(a.id); setPreviewId(null); }}>
                  <SkinHead account={a} name={a.username} size={40} />
                  <div className="acct-text">
                    <b>{a.username}</b>
                    <small className={a.kind === "microsoft" ? "ms" : "muted"}><Circle size={8} fill="currentColor" className="ic" />{a.kind === "microsoft" ? "Microsoft" : t("account.offline")}</small>
                  </div>
                  {a.active ? (
                    <span className="badge ok">{t("accounts.active")}</span>
                  ) : (
                    <button className="ghost sm" onClick={(e) => { e.stopPropagation(); api.accountSetActive(a.id).then(() => reload()); }}>
                      {t("accounts.setActive")}
                    </button>
                  )}
                  {a.kind === "microsoft" && (
                    <button className="ghost sm icon-only" title={t("profile.open")} aria-label={t("profile.open")} onClick={(e) => { e.stopPropagation(); setHistFor(a); }}>
                      <History size={14} />
                    </button>
                  )}
                  <button
                    className="ghost sm danger icon-only"
                    title={t("accounts.remove")}
                    aria-label={t("accounts.remove")}
                    onClick={(e) => {
                      e.stopPropagation();
                      if (confirm(t("accounts.confirmRemove", { name: a.username }))) api.accountRemove(a.id).then(() => reload(accounts.find((x) => x.id !== a.id)?.id));
                    }}
                  >
                    <X size={14} />
                  </button>
                </div>
              ))}
            </div>
          </section>

          <section ref={libRef} className={`panel pad-lg acc-card acc-lib ${dragging ? "drop" : ""}`}>
            <div className="section-head tight">
              <h3>{t("skins.library")} ({library.length})</h3>
              <button className="ghost" onClick={() => fileRef.current?.click()}><Upload size={14} className="ic" />{t("skins.upload")}</button>
              <input ref={fileRef} type="file" accept="image/png" multiple hidden onChange={(e) => { const fs = Array.from(e.target.files ?? []); e.target.value = ""; fs.slice(0, 10).forEach(addSkin); }} />
            </div>
            {library.length === 0 ? (
              <div className="skin-drop-empty muted">
                <Upload size={22} />
                <span>{t("skins.empty")}</span>
                <small>{t("skins.dropHint")}</small>
              </div>
            ) : (
              <div className="skin-grid">
                {library.map((s) => (
                  <div key={s.id} className={`skin-card ${previewId === s.id ? "sel" : ""}`}>
                    <button className="skin-thumb" onClick={() => setPreviewId(previewId === s.id ? null : s.id)} title={t("skins.preview")}>
                      <img src={s.dataUrl} alt="" draggable={false} />
                    </button>
                    <input className="skin-name" value={s.name} maxLength={40} onChange={(e) => setLibrary((l) => l.map((x) => (x.id === s.id ? { ...x, name: e.target.value } : x)))} onBlur={(e) => patchSkin(s.id, e.target.value, s.model)} />
                    <div className="btn-row">
                      <button
                        className={`primary sm ${flash === `apply:${s.id}` ? "done" : ""}`}
                        disabled={busy || !canApply}
                        title={canApply ? "" : t("skins.msOnly")}
                        onClick={() =>
                          account &&
                          run(async () => {
                            await api.skinApply(account.id, s.id);
                            setPreviewId(null);
                            await reload(account.id);
                            setRefreshNonce((n) => n + 1);
                            done(`apply:${s.id}`);
                          })
                        }
                      >
                        {flash === `apply:${s.id}` ? <><Check size={14} className="ic" />{t("skins.appliedShort")}</> : t("skins.applyShort")}
                      </button>
                      <button
                        className="ghost sm danger icon-only"
                        title={t("common.remove")}
                        aria-label={t("common.remove")}
                        onClick={() => {
                          api.skinDelete(s.id).catch(() => {});
                          setLibrary((l) => l.filter((x) => x.id !== s.id));
                          if (previewId === s.id) setPreviewId(null);
                        }}
                      >
                        <Trash2 size={14} />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            )}
            {dragging && <div className="drop-overlay"><Upload size={26} />{t("skins.dropHere")}</div>}
          </section>
        </div>

        <section className="panel pad-lg skin-panel acc-right">
          <h3>{t("accounts.preview")}{account ? ` · ${preview ? preview.name : account.username}` : ""}</h3>
          <div className="skin-stage">
            <SkinViewer skin={shownSkin} model={shownModel} cape={shownCape} anim={anim} />
            {!shownSkin && (
              <div className="skin-empty muted">
                {loadingSkin ? <span className="spinner" /> : account?.kind === "offline" ? t("accounts.offlineNoSkin") : t("accounts.noSkin")}
              </div>
            )}
          </div>
          <div className="studio-controls">
            <div className="seg" role="group" aria-label={t("accounts.model")}>
              {(["classic", "slim"] as Model[]).map((m) => (
                <button key={m} className={shownModel === m ? "on" : ""} onClick={() => setModel(m)}>{m === "slim" ? t("accounts.slim") : t("accounts.classic")}</button>
              ))}
            </div>
            <div className="seg" role="group" aria-label={t("accounts.animation")}>
              {(["walk", "run", "idle"] as Anim[]).map((a) => (
                <button key={a} className={anim === a ? "on" : ""} onClick={() => setAnim(a)}>{t(`accounts.anim.${a}`)}</button>
              ))}
            </div>
            {!preview && tex.cape && (
              <label className="check">
                <input type="checkbox" checked={showCape} onChange={(e) => setShowCape(e.target.checked)} />
                {t("accounts.showCape")}
              </label>
            )}
          </div>
        </section>
      </div>

      {toast && <div className={`toast ${toast.ok ? "ok" : "err"}`} role="status">{toast.text}</div>}
      {histFor && <ProfileModal account={histFor} onClose={() => setHistFor(null)} />}
    </div>
  );
}
