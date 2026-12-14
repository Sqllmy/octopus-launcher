import { useEffect, useRef, useState } from "react";
import { Circle, Plus, RefreshCw, Trash2, Upload, X } from "lucide-react";
import { listen } from "@tauri-apps/api/event";
import * as api from "../api";
import type { AccountView, DeviceCode, MsLogin, SkinItem } from "../api";
import { useTranslation } from "../i18n";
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
  const [info, setInfo] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const [library, setLibrary] = useState<SkinItem[]>([]);
  const [previewId, setPreviewId] = useState<string | null>(null); // skin z biblioteki w podglądzie
  const [anim, setAnim] = useState<Anim>("walk");
  const [skinData, setSkinData] = useState<string | null>(null);
  const [capeData, setCapeData] = useState<string | null>(null);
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

  // tekstury wybranego konta
  const skinUrl = account?.skinUrl;
  const capeUrl = account?.capeUrl;
  useEffect(() => {
    let off = false;
    setSkinData(null);
    if (skinUrl) api.msSkin(skinUrl).then((d) => !off && setSkinData(d)).catch(() => {});
    return () => {
      off = true;
    };
  }, [skinUrl]);
  useEffect(() => {
    let off = false;
    setCapeData(null);
    if (capeUrl) api.msSkin(capeUrl).then((d) => !off && setCapeData(d)).catch(() => {});
    return () => {
      off = true;
    };
  }, [capeUrl]);

  const run = async (fn: () => Promise<void>) => {
    setError(null);
    setInfo(null);
    setBusy(true);
    try {
      await fn();
    } catch (e) {
      setError(String(e));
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

  const patchSkin = (id: string, name: string, model: Model) => {
    setLibrary((l) => l.map((s) => (s.id === id ? { ...s, name, model } : s)));
    api.skinUpdate(id, name, model).catch(() => {});
  };

  const shownSkin = preview ? preview.dataUrl : skinData;
  const shownModel: Model = preview ? preview.model : (account?.skinVariant ?? "classic");
  const shownCape = preview ? null : capeData;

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

      {error && <div className="err">{error}</div>}
      {info && <div className="notice glass">{info}</div>}

      {adding && (
        <section className="panel pad-lg add-account">
          <h3>{t("accounts.add")}</h3>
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

      <div className="accounts-layout">
        <section className="panel pad-lg">
          <h3>{t("accounts.list")} ({accounts.length})</h3>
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
                <button
                  className="ghost sm danger"
                  title={t("accounts.remove")}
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

        <section className="panel pad-lg skin-panel">
          <h3>{t("accounts.preview")}{account ? ` · ${preview ? preview.name : account.username}` : ""}</h3>
          <div className="skin-stage">
            <SkinViewer skin={shownSkin} model={shownModel} cape={shownCape} anim={anim} />
            {!shownSkin && <div className="skin-empty muted">{account?.kind === "offline" ? t("accounts.offlineNoSkin") : t("accounts.noSkin")}</div>}
          </div>
          <div className="seg">
            {(["walk", "run", "idle"] as Anim[]).map((a) => (
              <button key={a} className={anim === a ? "on" : ""} onClick={() => setAnim(a)}>{t(`accounts.anim.${a}`)}</button>
            ))}
          </div>
          <small className="muted">
            {t("accounts.model")}: {shownModel === "slim" ? "Slim (3px)" : "Classic (4px)"}
            {shownCape ? ` · ${t("accounts.cape")}` : ""}
          </small>
          {account?.kind === "microsoft" && (
            <button className="ghost sm" disabled={busy} onClick={() => run(async () => { await api.accountRefresh(account.id); await reload(account.id); setInfo(t("accounts.refreshed")); })}>
              <RefreshCw size={14} className="ic" />{t("accounts.refresh")}
            </button>
          )}
        </section>
      </div>

      <section className="panel pad-lg">
        <div className="section-head tight">
          <h3>{t("skins.library")} ({library.length})</h3>
          <button className="ghost" onClick={() => fileRef.current?.click()}><Upload size={14} className="ic" />{t("skins.upload")}</button>
          <input ref={fileRef} type="file" accept="image/png" hidden onChange={(e) => { const f = e.target.files?.[0]; e.target.value = ""; if (f) addSkin(f); }} />
        </div>
        {library.length === 0 ? (
          <p className="muted">{t("skins.empty")}</p>
        ) : (
          <div className="skin-grid">
            {library.map((s) => (
              <div key={s.id} className={`skin-card ${previewId === s.id ? "sel" : ""}`}>
                <button className="skin-thumb" onClick={() => setPreviewId(previewId === s.id ? null : s.id)} title={t("skins.preview")}>
                  <img src={s.dataUrl} alt="" draggable={false} />
                </button>
                <input className="skin-name" value={s.name} maxLength={40} onChange={(e) => setLibrary((l) => l.map((x) => (x.id === s.id ? { ...x, name: e.target.value } : x)))} onBlur={(e) => patchSkin(s.id, e.target.value, s.model)} />
                <div className="seg">
                  {(["classic", "slim"] as Model[]).map((m) => (
                    <button key={m} className={s.model === m ? "on" : ""} onClick={() => patchSkin(s.id, s.name, m)}>{m === "slim" ? "Slim" : "Classic"}</button>
                  ))}
                </div>
                <div className="btn-row">
                  <button
                    className="primary sm"
                    disabled={busy || account?.kind !== "microsoft"}
                    title={account?.kind === "microsoft" ? "" : t("skins.msOnly")}
                    onClick={() =>
                      account &&
                      run(async () => {
                        await api.skinApply(account.id, s.id);
                        setPreviewId(null);
                        await reload(account.id);
                        setInfo(t("skins.applied"));
                      })
                    }
                  >
                    {t("skins.apply")}
                  </button>
                  <button
                    className="ghost sm danger"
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
      </section>
    </div>
  );
}
