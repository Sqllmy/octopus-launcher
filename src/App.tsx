import { lazy, Suspense, useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { useTranslation } from "./i18n";
import * as api from "./api";
import type { MissingFile, AccountView, ContentKind, Instance, JavaInstall, JavaProgress, LogLine, Progress, Settings, UpdateCheck, VersionEntry } from "./api";
const AccountsView = lazy(() => import("./components/AccountsView"));
import OctoHub from "./components/OctoHub";
import ContentBrowser from "./components/ContentBrowser";
import { configureNotifications, notify } from "./notifications";
import { useFeeds } from "./useFeeds";
import type { Section } from "./components/SettingsView";
import { applyUiScale, isOversizedDisplay } from "./uiScale";
import { applyTheme, parseTheme, type CustomTheme } from "./theme";
import { QueueProvider } from "./queue";
import MissingFilesModal from "./components/MissingFilesModal";
import InstanceDetail from "./components/InstanceDetail";
import AboutView from "./components/AboutView";
import { UpdateBanner } from "./components/UpdatesPanel";
import InstancesView from "./components/InstancesView";
import LogConsole from "./components/LogConsole";
import NewInstanceModal from "./components/NewInstanceModal";
import SettingsView from "./components/SettingsView";
import Sidebar, { type Tab } from "./components/Sidebar";
import Splash from "./components/Splash";
import MediaView, { type MediaPreset } from "./components/MediaView";
import NewsView from "./components/NewsView";
import FriendsView from "./components/FriendsView";
import { useMotion } from "./useMotion";
import Onboarding from "./components/Onboarding";
import Intro from "./components/Intro";
import DashboardView from "./components/DashboardView";
import TopBar, { type Phase, type ProgressView } from "./components/TopBar";

const MAX_LOG = 3000;
export default function App() {
  const { t, setLanguage } = useTranslation();
  const tRef = useRef(t);
  tRef.current = t;
  const [settings, setSettings] = useState<Settings | null>(null);
  const [instances, setInstances] = useState<Instance[]>([]);
  const [settingsSection, setSettingsSection] = useState<Section>("general");
  const [mediaPreset, setMediaPreset] = useState<MediaPreset | null>(null);
  const [updCheck, setUpdCheck] = useState<UpdateCheck | null>(null);
  const [updBusy, setUpdBusy] = useState(false);
  const [updErr, setUpdErr] = useState<string | null>(null);
  const [appVersion, setAppVersion] = useState("");
  // intro: wymagane od nightly-11 (lub OCTOPUS_FORCE_INTRO=1); w dev można je wywołać z Ustawień
  const [introEnforced, setIntroEnforced] = useState(false);
  const [introForce, setIntroForce] = useState(false);
  useEffect(() => {
    api.introEnforced().then(setIntroEnforced).catch(() => {});
    const h = () => setIntroForce(true);
    window.addEventListener("octopus:intro", h);
    return () => window.removeEventListener("octopus:intro", h);
  }, []);
  const [versions, setVersions] = useState<VersionEntry[]>([]);
  const [versionsError, setVersionsError] = useState<string | null>(null);
  const [javas, setJavas] = useState<JavaInstall[]>([]);
  const [javaProgress, setJavaProgress] = useState<Record<number, JavaProgress>>({});
  const [accounts, setAccounts] = useState<AccountView[]>([]);
  const [maxRam, setMaxRam] = useState(16);
  const [totalRam, setTotalRam] = useState(16);
  const [phase, setPhase] = useState<Phase>("idle");
  const phaseRef = useRef<Phase>("idle");
  phaseRef.current = phase;
  const [progress, setProgress] = useState<ProgressView | null>(null);
  const [logs, setLogs] = useState<LogLine[]>([]);
  const [tab, setTab] = useState<Tab>("home");
  const [unread, setUnread] = useState(0);
  useMotion(settings?.animatedBackgrounds ?? true, phase === "running");
  const [modal, setModal] = useState<"new" | null>(null);
  const [modsVersion, setModsVersion] = useState(0);
  const [browseKind, setBrowseKind] = useState<ContentKind>("mod");
  const [playingId, setPlayingId] = useState<string | null>(null);
  const [customThemes, setCustomThemes] = useState<CustomTheme[]>([]);
  const reloadThemes = useCallback(() => {
    api
      .listThemes()
      .then((fs) =>
        setCustomThemes(
          fs.flatMap((f) => {
            try {
              return [parseTheme(f.json, f.id)];
            } catch {
              return [];
            }
          }),
        ),
      )
      .catch(() => {});
  }, []);
  useEffect(reloadThemes, [reloadThemes]);
  const themePref = settings?.theme;
  useEffect(() => {
    if (themePref) applyTheme(themePref, customThemes);
  }, [themePref, customThemes]);
  const uiScalePref = settings?.uiScale;
  useEffect(() => {
    if (uiScalePref === undefined) return;
    void applyUiScale(uiScalePref);
  }, [uiScalePref]);
  // pierwsze uruchomienie: na ekranach > 2560×1440 domyślne okno gry to 1600×900 (jednorazowo; późniejsze zmiany użytkownika są respektowane)
  const winDefault = settings ? settings.windowDefaultApplied : undefined;
  const winCustom = settings ? settings.windowWidth > 0 || settings.windowHeight > 0 : false;
  useEffect(() => {
    if (winDefault !== false) return;
    let off = false;
    (async () => {
      const big = !winCustom && (await isOversizedDisplay());
      if (!off) setSettings((cur) => (cur && !cur.windowDefaultApplied ? { ...cur, windowDefaultApplied: true, ...(big ? { windowWidth: 1600, windowHeight: 900 } : {}) } : cur));
    })();
    return () => {
      off = true;
    };
  }, [winDefault, winCustom]);
  const resetProgress = useCallback(() => setProgress(null), []);
  const [missing, setMissing] = useState<{ id: string; name: string; files: MissingFile[] } | null>(null);
  const [splash, setSplash] = useState(true);
  const [updCounts, setUpdCounts] = useState<Record<string, number>>({});
  const instancesRef = useRef<Instance[]>([]);
  const setUpdCount = useCallback((id: string, n: number) => {
    setUpdCounts((m) => ({ ...m, [id]: n }));
    if (n > 0) {
      const name = instancesRef.current.find((i) => i.id === id)?.name ?? id;
      notify({
        category: "modUpdates",
        level: "update",
        key: `mods:${id}:${n}`,
        title: tRef.current("notif.modUpdates", { n, name }),
        action: { label: tRef.current("notif.show"), kind: "nav", target: `instance:${id}` },
      });
    }
  }, []);
  const stopRequested = useRef(false);
  const [entered, setEntered] = useState(false);
  const loaded = useRef(false);
  const tabRef = useRef(tab);
  tabRef.current = tab;
  const speedRef = useRef({ stage: "", t: 0, bytes: 0, speed: 0 });
  const instTimer = useRef<number | undefined>(undefined);

  const addLog = useCallback((l: LogLine) => {
    setLogs((prev) => [...prev.slice(-(MAX_LOG - 1)), l]);
    if (tabRef.current !== "console") setUnread((n) => n + 1);
  }, []);

  // OctoHub (eksperymentalny) zastępuje przeglądarkę treści: wszystkie skróty „dodaj mody/paczki” trafiają tam
  const octohubOn = !settings?.experimentalLegacyInstaller;
  const octohubRef = useRef(false);
  octohubRef.current = octohubOn;
  const openTab = (t: Tab) => {
    if (t === "browse" && octohubRef.current) t = "octohub";
    else if (t === "octohub" && !octohubRef.current) t = "browse";
    setTab(t);
    if (t === "console") setUnread(0);
  };
  useEffect(() => {
    if (settings && !settings.experimentalFriends) setTab((cur) => (cur === "friends" ? "home" : cur));
  }, [settings?.experimentalFriends]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    // przełączenie opcji działa od razu: widok, który znika z nawigacji, zamieniamy na jego odpowiednik
    setTab((cur) => (octohubOn && cur === "browse" ? "octohub" : !octohubOn && cur === "octohub" ? "browse" : cur));
  }, [octohubOn]);
  const feedUnread = useFeeds(tab, t);
  const openTabRef = useRef(openTab);
  openTabRef.current = openTab;

  const refreshInstances = useCallback(
    () => api.listInstances().then(setInstances).catch(() => {}),
    [],
  );

  const refreshJavas = useCallback(() => api.detectJava().then(setJavas).catch(() => {}), []);

  // zdarzenia z backendu
  useEffect(() => {
    const unlisten = [
      listen<LogLine>("launcher-log", (e) => addLog(e.payload)),
      listen<Progress>("install-progress", (e) => {
        const p = e.payload;
        const s = speedRef.current;
        const now = performance.now();
        if (s.stage !== p.stage) {
          speedRef.current = { stage: p.stage, t: now, bytes: p.bytesDone, speed: 0 };
        } else if (now - s.t >= 400) {
          const inst = ((p.bytesDone - s.bytes) / (now - s.t)) * 1000;
          s.speed = s.speed ? s.speed * 0.6 + inst * 0.4 : inst;
          s.t = now;
          s.bytes = p.bytesDone;
        }
        setProgress({ ...p, speed: speedRef.current.speed });
      }),
      listen<{ code: number | null }>("game-exit", (e) => {
        exitSeq.current++;
        setPhase("idle");
        setProgress(null);
        setPlayingId(null);
        refreshInstances();
        if (e.payload.code != null && e.payload.code !== 0 && !stopRequested.current) {
          notify({ category: "errors", level: "error", title: tRef.current("notif.gameCrashed", { code: e.payload.code }), action: { label: tRef.current("notif.openConsole"), kind: "nav", target: "console" } });
        }
        stopRequested.current = false;
        addLog({ source: "launcher", message: tRef.current("app.gameExited", { code: e.payload.code ?? "?" }) });
      }),
      listen<JavaProgress>("java-progress", (e) => {
        const p = e.payload;
        setJavaProgress((m) => ({ ...m, [p.major]: p }));
        if (p.stage === "done" || p.stage === "error" || p.stage === "rollback") {
          refreshJavas();
          setTimeout(() => setJavaProgress((m) => {
            const { [p.major]: _drop, ...rest } = m;
            return rest;
          }), 600);
        }
      }),
    ];
    return () => {
      unlisten.forEach((p) => p.then((f) => f()));
    };
  }, [addLog, refreshJavas, refreshInstances]);

  // start
  useEffect(() => {
    (async () => {
      const [s, mem, list, acc] = await Promise.all([
        api.loadSettings(),
        api.systemMemoryGb(),
        api.listInstances(),
        api.accountsList(),
      ]);
      setMaxRam(Math.max(2, Math.min(mem || 16, 32)));
      setTotalRam(mem || 16);
      setInstances(list);
      setAccounts(acc);
      setSettings({
        ...s,
        selectedInstance: list.some((i) => i.id === s.selectedInstance) ? s.selectedInstance : (list[0]?.id ?? null),
      });
      setLanguage(s.language ?? "");
      loaded.current = true;
      refreshJavas();
      try {
        setVersions(await api.getVersions());
      } catch (e) {
        setVersionsError(String(e));
      }
    })();
  }, [refreshJavas, setLanguage]);

  // zapis ustawień (z opóźnieniem)
  useEffect(() => {
    if (!settings || !loaded.current) return;
    const t = setTimeout(() => api.saveSettings(settings).catch(() => {}), 400);
    return () => clearTimeout(t);
  }, [settings]);

  const onSplashLeaving = useCallback(() => setEntered(true), []);
  const onSplashDone = useCallback(() => setSplash(false), []);

  const update = (patch: Partial<Settings>) => setSettings((cur) => (cur ? { ...cur, ...patch } : cur));

  // ---- aktualizacje launchera i powiadomienia ----
  const channelRef = useRef("stable");
  channelRef.current = settings?.updateChannel ?? "stable";
  instancesRef.current = instances;
  const checkLauncher = useCallback(async (manual: boolean) => {
    setUpdBusy(true);
    setUpdErr(null);
    try {
      const r = await api.checkLauncherUpdate(channelRef.current, manual);
      setUpdCheck(r);
      setSettings((cur) => (cur ? { ...cur, lastUpdateCheck: r.checkedAt } : cur));
      if (r.updateAvailable && r.latest) {
        notify({
          category: "launcherUpdate",
          level: "update",
          key: `launcher:${r.latest.tag}`,
          title: tRef.current("notif.launcherUpdate", { v: r.latest.tag }),
          body: r.latest.name,
          action: { label: tRef.current("upd.l.download"), kind: "url", target: r.latest.url },
        });
      }
    } catch (e) {
      if (manual) setUpdErr(String(e));
    } finally {
      setUpdBusy(false);
    }
  }, []);
  const startupChecked = useRef(false);
  useEffect(() => {
    if (!settings || startupChecked.current) return;
    startupChecked.current = true;
    if (settings.autoCheckUpdates) {
      const id = setTimeout(() => void checkLauncher(false), 2500);
      return () => clearTimeout(id);
    }
  }, [settings, checkLauncher]);
  useEffect(() => {
    api.appInfo().then((i) => setAppVersion(i.version)).catch(() => {});
  }, []);
  useEffect(() => {
    if (!settings) return;
    configureNotifications({
      enabled: {
        launcherUpdate: settings.notifyLauncherUpdate,
        modUpdates: settings.notifyModUpdates,
        downloads: settings.notifyDownloads,
        errors: settings.notifyErrors,
      },
      system: settings.systemNotifications,
    });
  }, [settings]);
  // Kreator (intro / pierwsza konfiguracja) i ekran startowy blokują klik w logo (panel marki) – nic nie reaguje pod spodem.
  const wizardActive = splash || introForce || (introEnforced && !!settings && !settings.introCompleted) || (!!settings && !settings.setupCompleted);
  // każde (ponowne) uruchomienie kreatora montuje go od nowa – zawsze od kroku 1
  const [wizardRun, setWizardRun] = useState(0);
  const setupDone = settings?.setupCompleted;
  useEffect(() => {
    if (setupDone === false) setWizardRun((n) => n + 1);
  }, [setupDone]);
  useEffect(() => {
    const h = (e: Event) => {
      const target = String((e as CustomEvent).detail ?? "");
      if (target.startsWith("settings:")) {
        setSettingsSection(target.slice(9) as Section);
        openTabRef.current("settings");
      } else if (target.startsWith("media:")) {
        const [, instanceId, kind] = target.split(":");
        setMediaPreset({ instanceId, n: Date.now() });
        openTabRef.current(kind === "screenshots" ? "screenshots" : "logs");
      } else if (target.startsWith("instance:")) {
        openTabRef.current("instances");
        update({ selectedInstance: target.slice(9) });
      } else openTabRef.current(target as Tab);
    };
    window.addEventListener("octopus:nav", h);
    return () => window.removeEventListener("octopus:nav", h);
  }, []);

  const changeInstance = (inst: Instance) => {
    setInstances((l) => l.map((i) => (i.id === inst.id ? inst : i)));
    window.clearTimeout(instTimer.current);
    instTimer.current = window.setTimeout(
      () => api.updateInstance(inst).catch((e) => addLog({ source: "error", message: String(e) })),
      400,
    );
  };

  const removeInstance = async (id: string) => {
    try {
      await api.deleteInstance(id);
      const rest = instances.filter((i) => i.id !== id);
      setInstances(rest);
      update({ selectedInstance: rest[0]?.id ?? null });
    } catch (e) {
      addLog({ source: "error", message: String(e) });
    }
  };

  const duplicate = async (id: string) => {
    try {
      await api.duplicateInstance(id);
      await refreshInstances();
    } catch (e) {
      addLog({ source: "error", message: String(e) });
    }
  };

  // Zdarzenie `game-exit` może przyjść, zanim `api.play` zwróci wynik (szybki crash) – wtedy nie wolno ustawić „running”.
  const exitSeq = useRef(0);
  const playInFlight = useRef(false);
  /** Uzgadnia stan UI z backendem: jeśli launcher nie jest zajęty, a UI wciąż blokuje grę – zwalnia blokadę. */
  const reconcileBusy = useCallback(() => {
    if (playInFlight.current) return;
    api
      .isBusy()
      .then((b) => {
        if (b || playInFlight.current) return;
        if (phaseRef.current === "idle") return;
        setPhase("idle");
        setPlayingId(null);
        setProgress(null);
      })
      .catch(() => {});
  }, []);

  const onPlay = async (id: string, quick?: api.QuickPlay) => {
    if (!settings) return;
    if (phase === "running" && playingId === id) {
      stopRequested.current = true;
      api.stopGame().catch((e) => addLog({ source: "error", message: String(e) }));
      return;
    }
    if (phase !== "idle") return;
    setLogs([]); // konsola zawiera wyłącznie logi bieżącej sesji
    update({ selectedInstance: id });
    setPlayingId(id);
    setPhase("installing");
    setProgress(null);
    speedRef.current = { stage: "", t: 0, bytes: 0, speed: 0 };
    playInFlight.current = true;
    const seq = exitSeq.current;
    try {
      await api.play({ ...settings, selectedInstance: id }, id, quick);
      if (exitSeq.current !== seq) {
        // gra zdążyła się zakończyć, zanim wywołanie wróciło: stan „idle” ustawił już listener
        setPhase("idle");
        setPlayingId(null);
        setProgress(null);
        return;
      }
      setPhase("running");
      setProgress(null);
    } catch (e) {
      notify({
        category: "errors",
        level: "error",
        title: tRef.current("notif.launchFailed"),
        body: String(e).slice(0, 300),
        action: { label: tRef.current("notif.openConsole"), kind: "nav", target: "console" },
      });
      setPhase("idle"); // pełny komunikat błędu trafia też do konsoli z backendu
      setPlayingId(null);
    } finally {
      playInFlight.current = false;
    }
  };

  const splashEl = splash ? <Splash ready={!!settings} onLeaving={onSplashLeaving} onDone={onSplashDone} /> : null;
  if (!settings) return <>{null}{splashEl}</>;

  const account = accounts.find((a) => a.active) ?? null;
  const accountOk = !!account;
  const canPlay = (id: string) =>
    accountOk && (phase === "idle" || (phase === "running" && playingId === id));
  const selected = instances.find((i) => i.id === settings.selectedInstance) ?? null;
  const playing = instances.find((i) => i.id === playingId) ?? null;
  const accountName = account?.username ?? "—";

  return (
    <>
    <QueueProvider
      mode={settings.queueMode}
      externalBusy={phase === "installing"}
      onTaskStart={resetProgress}
      onTaskDone={(title, error) => {
        reconcileBusy();
        return error
          ? notify({ category: "errors", level: "error", title: tRef.current("notif.taskFailed", { title }), body: error.slice(0, 300) })
          : notify({ category: "downloads", level: "success", title: tRef.current("notif.taskDone", { title }) });
      }}
    >
      <div className={`app ${entered ? "entered" : ""} side-${settings.sidebarSide}`}>
        <div className="main">
          <TopBar phase={phase} progress={progress} />
          <div className="workspace">
            <div className="view" key={tab}>
              {tab === "home" && (
                <DashboardView
                  instances={instances}
                  playingId={playingId}
                  running={phase === "running"}
                  busy={phase !== "idle"}
                  onPlay={onPlay}
                  banner={<UpdateBanner u={{ check: updCheck, busy: updBusy, error: updErr, onCheck: () => void checkLauncher(true) }} settings={settings} />}
                />
              )}
              {tab === "instances" && (
                <InstancesView
                  instances={instances}
                  selectedId={settings.selectedInstance}
                  playingId={playingId}
                  phase={phase}
                  groupVersions={settings.experimentalPackGrouping}
                  onSelect={(id) => update({ selectedInstance: id })}
                  onNew={() => setModal("new")}
                  onRefresh={refreshInstances}
                  updCounts={updCounts}
                  onUpdCount={setUpdCount}
                  renderDetail={(inst, g) => (
                    <InstanceDetail
                      key={inst.id}
                      inst={inst}
                      settings={settings}
                      javas={javas}
                      maxRam={maxRam}
                      phase={phase}
                      active={playingId === inst.id}
                      canPlay={canPlay(inst.id)}
                      refreshKey={modsVersion}
                      starred={g.data.starred.includes(inst.id)}
                      note={g.data.notes[inst.id] ?? ""}
                      onStar={() =>
                        g.update((d) => ({ ...d, starred: d.starred.includes(inst.id) ? d.starred.filter((x) => x !== inst.id) : [...d.starred, inst.id] }))
                      }
                      onNote={(n) => g.update((d) => ({ ...d, notes: { ...d.notes, [inst.id]: n } }), 600)}
                      onPlay={() => onPlay(inst.id)}
                      onChange={changeInstance}
                      onDelete={() => removeInstance(inst.id)}
                      onDuplicate={() => duplicate(inst.id)}
                      onAdd={(kind) => {
                        update({ selectedInstance: inst.id });
                        setBrowseKind(kind);
                        openTab("browse");
                      }}
                      onChanged={refreshInstances}
                      updCount={updCounts[inst.id]}
                      onUpdCount={setUpdCount}
                    />
                  )}
                />
              )}
              {tab === "octohub" && octohubOn && (
                <OctoHub
                  kind={browseKind}
                  onKind={setBrowseKind}
                  instances={instances}
                  instanceId={settings.selectedInstance}
                  onInstance={(id) => update({ selectedInstance: id })}
                  onInstalled={() => {
                    setModsVersion((v) => v + 1);
                    refreshInstances();
                  }}
                  onModpack={(inst) => {
                    update({ selectedInstance: inst.id });
                    refreshInstances();
                    api.missingFiles(inst.id, true).then((files) => files.length > 0 && setMissing({ id: inst.id, name: inst.name, files })).catch(() => {});
                  }}
                />
              )}
              {tab === "browse" && (
                <ContentBrowser
                  instances={instances}
                  instanceId={settings.selectedInstance}
                  kind={browseKind}
                  settings={settings}
                  onKind={setBrowseKind}
                  onInstance={(id) => update({ selectedInstance: id })}
                  onInstalled={() => {
                    setModsVersion((v) => v + 1);
                    refreshInstances();
                  }}
                  onModpack={(inst) => {
                    update({ selectedInstance: inst.id });
                    refreshInstances();
                    api.missingFiles(inst.id, true).then((files) => files.length > 0 && setMissing({ id: inst.id, name: inst.name, files })).catch(() => {});
                  }}
                />
              )}
              {tab === "settings" && (
                <SettingsView
                  settings={settings}
                  javas={javas}
                  javaProgress={javaProgress}
                  maxRam={maxRam}
                  account={account}
                  customThemes={customThemes}
                  onReloadThemes={reloadThemes}
                  logs={logs}
                  onChange={update}
                  onInstallJava={(m) =>
                    api.installJava(m).catch((e) => addLog({ source: "error", message: `Java ${m}: ${String(e)}` }))
                  }
                  onRemoveJava={(m) => api.removeJava(m).then(refreshJavas)}
                  onManageAccount={() => openTab("accounts")}
                  section={settingsSection}
                  onSection={setSettingsSection}
                  update={{ check: updCheck, busy: updBusy, error: updErr, onCheck: () => void checkLauncher(true) }}
                />
              )}
              {tab === "friends" && settings.experimentalFriends && <FriendsView />}
              {tab === "news" && <NewsView />}
              {(tab === "screenshots" || tab === "logs") && <MediaView mode={tab} instances={instances} preset={mediaPreset} />}
              {tab === "about" && <AboutView settings={settings} update={{ check: updCheck, busy: updBusy, error: updErr, onCheck: () => void checkLauncher(true) }} />}
              {tab === "accounts" && (
                <Suspense fallback={null}>
                  <AccountsView accounts={accounts} onAccounts={setAccounts} />
                </Suspense>
              )}
              {tab === "console" && <LogConsole lines={logs} onClear={() => setLogs([])} running={phase === "running"} />}
            </div>
          </div>
        </div>
        <Sidebar
          tab={tab}
          onTab={openTab}
          unread={unread}
          running={phase === "running"}
          accountName={accountName}
          account={account}
          onAccount={() => openTab("accounts")}
          onNew={() => setModal("new")}
          navLocked={wizardActive}
          version={appVersion}
          progress={progress}
          badges={feedUnread}
          octohub={octohubOn}
          showSupport={!!settings.showSupportButtons}
          friends={!!settings.experimentalFriends}
          installingName={phase === "installing" ? (playing?.name ?? selected?.name ?? "") : null}
        />
      </div>

      {(introForce || (introEnforced && !settings.introCompleted)) && (
        <Intro
          onDone={() => {
            setIntroForce(false);
            update({ introCompleted: true });
          }}
        />
      )}

      {!settings.setupCompleted && (introEnforced ? settings.introCompleted : true) && !introForce && (
        <Onboarding
          key={`wizard-${wizardRun}`}
          settings={settings}
          onChange={update}
          accounts={accounts}
          onAccounts={setAccounts}
          maxRam={maxRam}
          totalRam={totalRam}
          customThemes={customThemes}
          javas={javas}
          javaProgress={javaProgress}
          onInstallJava={(m) => api.installJava(m).catch((e) => addLog({ source: "error", message: `Java ${m}: ${String(e)}` }))}
          onRemoveJava={(m) => api.removeJava(m).then(refreshJavas)}
          onInstancesDirChanged={refreshInstances}
          onFinish={() => {}}
        />
      )}

      {modal === "new" && (
        <NewInstanceModal
          versions={versions}
          versionsError={versionsError}
          onClose={() => setModal(null)}
          onCreated={(inst) => {
            setInstances((l) => [...l, inst]);
            update({ selectedInstance: inst.id });
            setModal(null);
            setTab("instances");
          }}
        />
      )}
      {missing && <MissingFilesModal instanceId={missing.id} name={missing.name} initial={missing.files} onClose={() => setMissing(null)} />}
    </QueueProvider>
    {splashEl}
    </>
  );
}
