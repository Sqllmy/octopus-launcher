import { invoke } from "@tauri-apps/api/core";
import { i18nText } from "./i18n";

export interface VersionEntry {
  id: string;
  type: "release" | "snapshot" | "old_beta" | "old_alpha" | string;
  releaseTime: string;
}

export type Loader = "vanilla" | "fabric" | "forge" | "neoforge";
export type ModSource = "modrinth" | "curseforge" | "ftb";
export type ContentKind = "mod" | "modpack" | "shader" | "resourcepack";
export type DirKind = "mods" | "shaderpacks" | "resourcepacks" | "saves";
export type Sort = "downloads" | "newest" | "updated" | "relevance";

export interface Instance {
  id: string;
  name: string;
  mcVersion: string;
  loader: Loader;
  loaderVersion?: string | null;
  color: string;
  icon: string;
  ramGb: number | null;
  javaPath: string | null;
  /** Nadpisania ustawień globalnych (null = wartość globalna). */
  ramMinGb?: number | null;
  jvmArgs?: string | null;
  windowWidth?: number | null;
  windowHeight?: number | null;
  fullscreen?: boolean | null;
  created: number;
  playtimeSecs: number;
  lastPlayed: number;
  modsCount?: number;
  iconData?: string | null;
}

export interface NewInstance {
  name: string;
  mcVersion: string;
  loader: Loader;
  color: string;
  icon: string;
}

export interface GlobalGame {
  applyOnLaunch: boolean;
  renderDistance: number | null;
  fov: number | null;
  soundMaster: number | null;
  soundMusic: number | null;
  maxFps: number | null;
  fullscreen: boolean | null;
  guiScale: number | null;
}

export interface Settings {
  ramGb: number;
  ramMinGb: number;
  windowWidth: number;
  windowHeight: number;
  windowDefaultApplied: boolean;
  fullscreen: boolean;
  javaPath: string | null;
  azureClientId: string;
  curseforgeKey: string;
  selectedInstance: string | null;
  language: string;
  theme: string;
  jvmArgs: string;
  /** Skala UI w %: 0 = automatyczna, inaczej 50–200 co 25. */
  uiScale: number;
  /** Kolejka zadań: "fifo" (w kolejności dodania) | "lifo" (najnowsze najpierw). */
  queueMode: "fifo" | "lifo";
  /** Eksperymentalne: eksport `.0cto`. */
  experimentalOctoExport: boolean;
  /** Eksperymentalne: grupowanie wersji tej samej paczki na liście instancji. */
  experimentalPackGrouping: boolean;
  /** Eksperymentalne (Beta): nakładka z metrykami w grze. */
  /** Nakładka: krycie tła w % (20–100), narożnik okna gry i tryb ("corner" | "fit"). */
  /** Globalne ustawienia gry zapisywane do options.txt (null = nie zmieniaj). */
  /** Animowane tła motywów specjalnych (wstrzymywane bez fokusu i podczas gry). */
  animatedBackgrounds: boolean;
  /** Położenie paska bocznego. */
  sidebarSide: "left" | "right";
  globalGame: GlobalGame;
  updateChannel: "stable" | "rc" | "nightly";
  autoCheckUpdates: boolean;
  lastUpdateCheck: number;
  notifyLauncherUpdate: boolean;
  notifyModUpdates: boolean;
  notifyDownloads: boolean;
  notifyErrors: boolean;
  systemNotifications: boolean;
  /** Obowiązkowa konfiguracja początkowa ukończona. */
  setupCompleted: boolean;
  /** Ekran powitalny zatwierdzony (wymagany od nightly-11). */
  introCompleted: boolean;
  /** Eksperymentalne: OctoHub zastępuje standardową przeglądarkę treści. */
  experimentalOctohub: boolean;
  /** Eksperymentalne: dawna przeglądarka treści zamiast OctoHuba. */
  experimentalLegacyInstaller: boolean;
  showSupportButtons: boolean;
  experimentalFriends: boolean;
  /** Własny katalog instancji (pusty = domyślny). */
  instancesDir: string;
}

export interface JavaInstall {
  path: string;
  major: number;
  version: string;
  managed: boolean;
}

export interface LogLine {
  source: "launcher" | "game" | "error";
  message: string;
}

export interface Progress {
  stage: string;
  done: number;
  total: number;
  bytesDone: number;
  bytesTotal: number;
}

export interface JavaProgress {
  major: number;
  stage: "download" | "extract" | "done" | "error" | "rollback";
  done: number;
  total: number;
}

export interface ModHit {
  source: ModSource;
  projectId: string;
  title: string;
  description: string;
  iconUrl: string | null;
  downloads: number;
  author: string;
  /** ISO-8601 albo sekundy unixowe jako tekst; pusty, gdy brak. */
  updated: string;
  loaders: string[];
  gameVersions: string[];
  categories: string[];
}

export interface InstallResult {
  installed: string[];
  skipped: string[];
}

export interface ContentFile {
  file: string;
  size: number;
  enabled: boolean;
  isDir: boolean;
}

export interface AccountView {
  id: string;
  kind: "microsoft";
  username: string;
  uuid: string;
  skinUrl?: string | null;
  skinVariant?: "classic" | "slim" | null;
  capeUrl?: string | null;
  active: boolean;
}

export interface SkinItem {
  id: string;
  name: string;
  model: "classic" | "slim";
  dataUrl: string;
}

export interface GalleryItem {
  url: string;
  title: string | null;
  description: string | null;
}

export interface ProjectDetail {
  source: ModSource;
  projectId: string;
  title: string;
  summary: string;
  body: string;
  bodyFormat: "markdown" | "html";
  iconUrl: string | null;
  author: string;
  downloads: number;
  followers: number | null;
  updated: string;
  published: string;
  categories: string[];
  loaders: string[];
  gameVersions: string[];
  gallery: GalleryItem[];
  externalUrl: string;
  license: string | null;
  links: { name: string; url: string }[];
}

export interface ProjectVersion {
  id: string;
  name: string;
  versionNumber: string;
  versionType: "release" | "beta" | "alpha" | string;
  gameVersions: string[];
  loaders: string[];
  datePublished: string;
  downloads: number;
  filename: string | null;
  size: number | null;
  /** Paczka serwerowa tej wersji; `null` = źródło jej nie udostępnia. */
  serverPack: ServerPackInfo | null;
}

export interface ServerPackInfo {
  kind: "file" | "installer";
  filename: string | null;
  size: number | null;
}
export interface ServerPackResult {
  path: string;
  filename: string;
  size: number;
}
/** Pobiera paczkę serwerową do `<dane>/exports/server-packs/` (adres wyznacza backend). */
export const downloadServerPack = (source: string, projectId: string, versionId: string) => invoke<ServerPackResult>("download_server_pack", { source, projectId, versionId });

export interface Changelog {
  format: "markdown" | "html";
  text: string;
}

export interface AppInfo {
  version: string;
  os: string;
  arch: string;
  dataDir: string;
  authors: string;
  license: string;
  repository: string;
  tauriVersion: string;
  instancesDir: string;
  runtimeDir: string;
  customDir: string;
}

export interface ReleaseInfo {
  tag: string;
  name: string;
  url: string;
  notes: string;
  prerelease: boolean;
  publishedAt: string;
}
export interface UpdateCheck {
  current: string;
  channel: string;
  latest: ReleaseInfo | null;
  updateAvailable: boolean;
  checkedAt: number;
}
export interface UpdaterProgress {
  downloaded: number;
  total: number | null;
  stage: "downloading" | "installing";
}
export const introEnforced = () => invoke<boolean>("intro_enforced");
export const installLauncherUpdate = (channel: string, tag?: string) => invoke<string>("install_launcher_update", { channel, tag: tag ?? null });
export const appRestart = () => invoke<void>("app_restart");
export const checkLauncherUpdate = (channel: string, force = false) => invoke<UpdateCheck>("check_launcher_update", { channel, force });
export interface ReleaseEntry extends ReleaseInfo {
  /** Najnowsze wydanie kanału. */
  latest: boolean;
  /** To zainstalowana wersja. */
  installed: boolean;
}
export const listLauncherReleases = (channel: string, force = false) => invoke<ReleaseEntry[]>("list_launcher_releases", { channel, force });

export interface RoadmapCard {
  id: string;
  name: string;
  desc: string;
  labels: { name: string; color: string }[];
  url: string;
}
export interface ChangelogEntry {
  id: string;
  version: string;
  body: string;
  labels: { name: string; color: string }[];
  url: string;
  list: string;
}
export interface NewsEntry {
  id: string;
  title: string;
  body: string;
  labels: { name: string; color: string }[];
  url: string;
  list: string;
  updatedAt: string;
}
export interface RoadmapColumn {
  id: string;
  name: string;
  cards: RoadmapCard[];
}
export interface Roadmap {
  boardUrl: string;
  columns: RoadmapColumn[];
  changelog: ChangelogEntry[];
  news: NewsEntry[];
  fetchedAt: number;
}
const roadmapListeners = new Set<(r: Roadmap) => void>();
/** Subskrypcja każdego pobrania danych z Trello (roadmapa, dziennik zmian, aktualności). */
export const onRoadmap = (cb: (r: Roadmap) => void) => {
  roadmapListeners.add(cb);
  return () => void roadmapListeners.delete(cb);
};
export const getRoadmap = async (force = false) => {
  const r = await invoke<Roadmap>("get_roadmap", { force });
  roadmapListeners.forEach((l) => l(r));
  return r;
};
export const feedSeen = () => invoke<{ changelog: string; news: string }>("feed_seen");
export const feedMarkSeen = (kind: "changelog" | "news", id: string) => invoke<void>("feed_mark_seen", { kind, id });

export interface Screenshot {
  id: string;
  filename: string;
  filePath: string;
  instanceId: string;
  instanceName: string;
  sizeBytes: number;
  createdAt: number;
  width: number;
  height: number;
}
export interface LogFile {
  filePath: string;
  filename: string;
  category: "crash" | "latest" | "archive";
  instanceId: string;
  instanceName: string;
  sizeBytes: number;
  modifiedAt: number;
}
export interface LogContent {
  content: string;
  truncated: boolean;
  suspectedMods: string[];
}
export const listScreenshots = (instanceId: string | null) => invoke<Screenshot[]>("list_screenshots", { instanceId });
export const deleteScreenshot = (filePath: string) => invoke<void>("delete_screenshot", { filePath });
export const renameScreenshot = (filePath: string, newName: string) => invoke<string>("rename_screenshot", { filePath, newName });
export const copyScreenshot = (filePath: string) => invoke<void>("copy_screenshot_to_clipboard", { filePath });
export const revealInFileManager = (filePath: string) => invoke<void>("reveal_in_file_manager", { filePath });
export const listInstanceLogs = (instanceId: string | null) => invoke<LogFile[]>("list_instance_logs", { instanceId });
export const readInstanceLog = (filePath: string) => invoke<LogContent>("read_instance_log", { filePath });
export const previewLogShare = (content: string) => invoke<{ content: string; redactions: number }>("preview_log_share", { content });
export const uploadLogToMclogs = (content: string) => invoke<{ url: string; raw: string }>("upload_log_to_mclogs", { content });

export interface LocaleFile {
  code: string;
  content: string;
  format: string;
}

export interface MsLogin {
  ok: boolean;
  username: string | null;
  uuid: string | null;
  error: string | null;
}

export const getVersions = () => invoke<VersionEntry[]>("get_versions");
export const loadSettings = () => invoke<Settings>("load_settings");
export const saveSettings = (settings: Settings) => invoke<void>("save_settings", { settings });
export const systemMemoryGb = () => invoke<number>("system_memory_gb");
export const openUrl = async (url: string) => {
  try {
    await invoke<void>("open_url", { url });
  } catch (e) {
    const m = /^confirm:(.+)$/.exec(String(e));
    if (!m) throw e;
    // host spoza listy zaufanych: pytamy użytkownika o zgodę
    if (window.confirm(i18nText("link.confirm", { host: m[1] }))) await invoke<void>("open_url", { url, confirmed: true });
  }
};
export const openInstanceDir = (id: string) => invoke<void>("open_instance_dir", { id });

export const detectJava = () => invoke<JavaInstall[]>("detect_java");
export const installJava = (major: number) => invoke<void>("install_java", { major });
export interface JavaBundleItem {
  major: number;
  status: "installed" | "skipped" | "failed" | "rolledBack";
  error: string | null;
}
export const installJavaBundle = () => invoke<JavaBundleItem[]>("install_java_bundle");
export const removeJava = (major: number) => invoke<void>("remove_java", { major });

export const listInstances = () => invoke<Instance[]>("list_instances");
export const createInstance = (n: NewInstance) => invoke<Instance>("create_instance", { new: n });
export const updateInstance = (instance: Instance) => invoke<void>("update_instance", { instance });
export const deleteInstance = (id: string) => invoke<void>("delete_instance", { id });

export const duplicateInstance = (id: string) => invoke<Instance>("duplicate_instance", { id });
export const listContent = (id: string, kind: DirKind) => invoke<ContentFile[]>("list_content", { id, kind });
export const toggleContent = (id: string, kind: DirKind, file: string) =>
  invoke<string>("toggle_content", { id, kind, file });
export const removeContent = (id: string, kind: DirKind, file: string) =>
  invoke<void>("remove_content", { id, kind, file });
export const searchContent = (
  source: ModSource,
  kind: ContentKind,
  query: string,
  mcVersion: string,
  loader: string,
  categories: string[],
  sort: Sort,
  offset = 0,
  limit = 24,
) => invoke<ModHit[]>("search_content", { source, kind, query, mcVersion, loader, categories, sort, offset, limit });
export const installContent = (
  source: ModSource,
  kind: ContentKind,
  instanceId: string,
  projectId: string,
  versionId?: string,
) => invoke<InstallResult>("install_content", { source, kind, instanceId, projectId, versionId: versionId ?? null });
export const installModpack = (source: ModSource, projectId: string, versionId?: string, iconUrl?: string | null) =>
  invoke<Instance>("install_modpack", { source, projectId, versionId: versionId ?? null, iconUrl: iconUrl ?? null });
export const setInstanceIcon = (id: string, dataUrl: string) => invoke<void>("set_instance_icon", { id, dataUrl });
export const clearInstanceIcon = (id: string) => invoke<void>("clear_instance_icon", { id });
export const getProject = (source: ModSource, kind: ContentKind, projectId: string) =>
  invoke<ProjectDetail>("get_project", { source, kind, projectId });
export const getProjectVersions = (
  source: ModSource,
  kind: ContentKind,
  projectId: string,
  mcVersion: string,
  loader: string,
  offset = 0,
) => invoke<ProjectVersion[]>("get_project_versions", { source, kind, projectId, mcVersion, loader, offset });
export const getChangelog = (source: ModSource, projectId: string, versionId: string) =>
  invoke<Changelog>("get_changelog", { source, projectId, versionId });

export const accountsList = () => invoke<AccountView[]>("accounts_list");
export const accountSetActive = (id: string) => invoke<void>("account_set_active", { id });
export const accountRemove = (id: string) => invoke<void>("account_remove", { id });
export const accountRefresh = (id: string) => invoke<AccountView>("account_refresh", { id });
export const skinLibrary = () => invoke<SkinItem[]>("skin_library");
export const skinAdd = (name: string, model: string, dataUrl: string) => invoke<SkinItem>("skin_add", { name, model, dataUrl });
export const skinAddPath = (path: string) => invoke<SkinItem>("skin_add_path", { path });
export const skinUpdate = (id: string, name: string, model: string) => invoke<void>("skin_update", { id, name, model });
export const skinDelete = (id: string) => invoke<void>("skin_delete", { id });
export const skinApply = (accountId: string, skinId: string) => invoke<AccountView>("skin_apply", { accountId, skinId });
export const msBeginBrowser = () => invoke<void>("ms_begin_browser");
export const msCancel = () => invoke<void>("ms_cancel");
export interface ProfileHistory {
  names: { name: string; seen: number }[];
  skins: { hash: string; variant: string; seen: number; dataUrl: string | null }[];
}
export const profileSkin = (uuid: string, force = false) => invoke<{ dataUrl: string; variant: string; cached: boolean } | null>("profile_skin", { uuid, force });
export const profileHistory = (uuid: string) => invoke<ProfileHistory>("profile_history", { uuid });
export const msSkin = (url?: string | null) => invoke<string | null>("ms_skin", { url: url ?? null });

export const listLocales = () => invoke<LocaleFile[]>("list_locales");
export const appInfo = () => invoke<AppInfo>("app_info");
export const openDataDir = (sub = "") => invoke<void>("open_data_dir", { sub });
export const clearCache = () => invoke<number>("clear_cache");
export const exportLogs = (lines: string[]) => invoke<string>("export_logs", { lines });

export interface QuickPlay {
  kind: "server" | "world";
  value: string;
}
export const play = (settings: Settings, instanceId: string, quick?: QuickPlay) => invoke<void>("play", { settings, instanceId, quick: quick ?? null });

export interface ServerEntry {
  name: string;
  address: string;
  icon: string | null;
}
export interface WorldEntry {
  folder: string;
  name: string;
  lastPlayed: number;
  icon: string | null;
}
export interface DashboardExtras {
  servers: ServerEntry[];
  worlds: WorldEntry[];
}
export interface DashboardStats {
  mods: number;
  diskBytes: number;
  freeBytes: number | null;
}
export const dashboardExtras = (instanceId: string) => invoke<DashboardExtras>("dashboard_extras", { instanceId });
export interface ExportResult {
  path: string;
  size: number;
  instances: number;
  files: number;
}
/** Eksport paczek do formatu `.0cto` (Beta). */
export const export0cto = (instanceIds: string[], items: string[]) => invoke<ExportResult>("export_0cto", { instanceIds, items });
export interface ExportItem {
  name: string;
  isDir: boolean;
  files: number;
  size: number;
  defaultOn: boolean;
}
/** Elementy instancji możliwe do eksportu (lista dozwolonych) wraz z szacowanym rozmiarem. */
export const plan0cto = (instanceIds: string[]) => invoke<ExportItem[]>("plan_0cto", { instanceIds });

export interface ArchiveEntry {
  path: string;
  size: number;
  compressed: number;
  isDir: boolean;
}
export interface ArchiveIssue {
  code: string;
  path: string | null;
}
export interface ArchiveReport {
  path: string;
  kind: "0cto" | "zip";
  archiveSize: number;
  entriesTotal: number;
  entries: ArchiveEntry[];
  uncompressedTotal: number;
  manifest: { formatVersion: number; createdAt: number; launcherVersion: string; includesWorlds: boolean; instances: { name: string; mcVersion: string; loader: string; files: number }[] } | null;
  issues: ArchiveIssue[];
  safe: boolean;
}
export interface ExportFile {
  path: string;
  name: string;
  size: number;
  modified: number;
}
/** Podgląd `.zip` / `.0cto` bez rozpakowywania (z kontrolą Zip Slip / Zip Bomb). */
export const inspectArchive = (path: string) => invoke<ArchiveReport>("inspect_archive", { path });
export const listExports = () => invoke<ExportFile[]>("list_exports");
export const isBusy = () => invoke<boolean>("is_busy");
export const dashboardStats = () => invoke<DashboardStats>("dashboard_stats");
export const stopGame = () => invoke<void>("stop_game");

export interface MissingFile {
  modId: number;
  fileId: number;
  fileName: string;
  url: string;
  modName: string;
  origin?: "curseforge" | "modrinth";
  relPath?: string | null;
}
export const missingFiles = (id: string, scan: boolean) => invoke<MissingFile[]>("missing_files", { id, scan });
export const installModpackZip = (path: string) => invoke<Instance>("install_modpack_zip", { path });
export const missingFromModrinth = (id: string) => invoke<MissingFile[]>("missing_from_modrinth", { id });
export const missingFromCurseforge = (id: string) => invoke<MissingFile[]>("missing_from_curseforge", { id });
export const cfBuiltin = () => invoke<boolean>("cf_builtin");

export interface ThemeFile {
  id: string;
  json: string;
}
export const listThemes = () => invoke<ThemeFile[]>("list_themes");
export const saveTheme = (id: string, json: string) => invoke<void>("save_theme", { id, json });
export const deleteTheme = (id: string) => invoke<void>("delete_theme", { id });
export const saveLocale = (code: string, content: string) => invoke<void>("save_locale", { code, content });
export const syncLocales = () => invoke<void>("sync_locales");
export const writeExport = (filename: string, content: string) => invoke<string>("write_export", { filename, content });

export interface Favorite {
  id: string;
  kind: "mod" | "shader" | "resourcepack";
  name: string;
  file?: string | null;
  source: "modrinth" | "curseforge" | "local";
  projectId?: string | null;
  iconUrl?: string | null;
  mcVersions: string[];
  loaders: string[];
  added: number;
}
export interface ApplyResult {
  copied: string[];
  installed: string[];
  skipped: string[];
  failed: string[];
}
export const favoritesList = () => invoke<Favorite[]>("favorites_list");
export const favoriteAddFile = (instanceId: string, kind: string, file: string, name: string, mcVersions: string[], loaders: string[]) =>
  invoke<Favorite>("favorite_add_file", { instanceId, kind, file, name, mcVersions, loaders });
export const favoriteAddProject = (source: string, kind: string, projectId: string, name: string, iconUrl: string | null, mcVersions: string[], loaders: string[]) =>
  invoke<Favorite>("favorite_add_project", { source, kind, projectId, name, iconUrl, mcVersions, loaders });
export const favoriteUpdate = (id: string, name: string, mcVersions: string[], loaders: string[]) => invoke<void>("favorite_update", { id, name, mcVersions, loaders });
export const favoriteRemove = (id: string) => invoke<void>("favorite_remove", { id });
export const favoritesApply = (instanceId: string, kinds?: string[]) => invoke<ApplyResult>("favorites_apply", { instanceId, kinds: kinds ?? null });

export interface FavPack {
  id: string;
  name: string;
  items: string[];
  created: number;
}
export interface PackItem {
  favId: string;
  name: string;
  kind: "mod" | "shader" | "resourcepack";
  status: "compatible" | "universal" | "unsupported";
}
export const favPacksList = () => invoke<FavPack[]>("fav_packs_list");
export const favPackSave = (id: string | null, name: string, items: string[]) => invoke<FavPack>("fav_pack_save", { id, name, items });
export const favPackRemove = (id: string) => invoke<void>("fav_pack_remove", { id });
export const favPackPreview = (packId: string, mcVersion: string, loader: string) => invoke<PackItem[]>("fav_pack_preview", { packId, mcVersion, loader });
export const favPackApply = (packId: string, instanceId: string) => invoke<ApplyResult>("fav_pack_apply", { packId, instanceId });
export const favPackCreateInstance = (packId: string, n: NewInstance) => invoke<{ instance: Instance; result: ApplyResult }>("fav_pack_create_instance", { packId, new: n });

export interface ModUpdate {
  file: string;
  name: string;
  source: "modrinth" | "curseforge";
  projectId: string;
  currentVersion: string;
  newVersion: string;
  newFile: string;
  url: string;
  sha1: string | null;
  size: number | null;
  enabled: boolean;
}
export interface InstanceUpdates {
  instanceId: string;
  instanceName: string;
  checked: number;
  updates: ModUpdate[];
  error: string | null;
}
export const checkModUpdates = (instanceIds: string[]) => invoke<InstanceUpdates[]>("check_mod_updates", { instanceIds });
export const applyModUpdates = (instanceId: string, updates: ModUpdate[]) =>
  invoke<{ updated: string[]; failed: string[] }>("apply_mod_updates", { instanceId, updates });

// ---------- grupy instancji ----------
export interface InstanceGroup {
  id: string;
  name: string;
  collapsed: boolean;
}
export interface InstanceGroups {
  groups: InstanceGroup[];
  assign: Record<string, string>;
  starred: string[];
  notes: Record<string, string>;
  collapsedBuiltin: string[];
}
export const instanceGroups = () => invoke<InstanceGroups>("instance_groups");
export const instanceGroupsSet = (groups: InstanceGroups) => invoke<InstanceGroups>("instance_groups_set", { groups });

export const setInstancesDir = (path: string) => invoke<string>("set_instances_dir", { path });
export const factoryReset = (deleteInstances: boolean) => invoke<Settings>("factory_reset", { deleteInstances });

// ---------- OctoHub (tylko kompilacje notr) ----------
export interface HubItem {
  key: string;
  title: string;
  author: string;
  description: string;
  iconUrl: string | null;
  downloads: number;
  sources: ModSource[];
  primary: ModHit;
  variants: ModHit[];
}
export interface HubStatus {
  source: ModSource;
  state: "ok" | "error" | "skipped";
  message: string | null;
  count: number;
}
export const isNotrBuild = () => invoke<boolean>("is_notr_build");
export const octohubSearch = (
  kind: ContentKind,
  query: string,
  mcVersion: string,
  loader: string,
  categories: string[],
  sort: Sort,
  source: string,
  page: number,
  limit: number,
) => invoke<{ items: HubItem[]; statuses: HubStatus[] }>("octohub_search", { kind, query, mcVersion, loader, categories, sort, source, page, limit });

export interface GameMetrics {
  running: boolean;
  cpuPercent: number;
  sysCpuPercent: number;
  memMb: number;
  sysMemUsedMb: number;
  sysMemTotalMb: number;
  sessionSecs: number;
  /** null – system nie udostępnia przenośnego odczytu GPU. */
  gpuPercent: number | null;
  /** Okno gry w pikselach fizycznych; null, gdy nieznane. */
}
export const gameMetrics = () => invoke<GameMetrics>("game_metrics");

// ---- Diagnostyka, naprawa modów, RAM, ustawienia gry (rc.5) ----
export type DiagCategory = "missingMod" | "outdatedMod" | "java" | "modCrash" | "graphics" | "memory" | "unknown";
export interface SuggestedAction {
  kind: "installMod" | "updateMod" | "installJava" | "increaseRam" | "disableMod" | "updateDrivers";
  target: string | null;
}
export interface DiagnosticIssue {
  category: DiagCategory;
  severity: "error" | "warning";
  title: string;
  summary: string;
  culprit: string | null;
  requiredVersion: string | null;
  logSnippet: string;
  anchor: string;
  suggestedAction: SuggestedAction | null;
}
export const analyzeLog = (content: string, filename: string, instanceId: string | null) =>
  invoke<DiagnosticIssue[]>("analyze_log", { content, filename, instanceId });
export interface Analysis {
  issues: DiagnosticIssue[];
  hasLatest: boolean;
  crashReport: string | null;
  hsErr: string | null;
  modsScanned: number;
}
export interface RepairCandidate {
  source: "modrinth" | "curseforge";
  projectId: string;
  projectTitle: string;
  modId: string;
  kind: "install" | "update";
  oldFile: string | null;
  oldVersion: string | null;
  newVersion: string;
  newFile: string;
  url: string;
  sha1: string | null;
  size: number | null;
}
export interface RepairPlan {
  candidate: RepairCandidate | null;
  manualUrl: string;
  note: string | null;
}
export interface RepairResult {
  installed: string;
  backup: string | null;
}
export interface RamAdvice {
  tier: "light" | "medium" | "large" | "huge";
  mods: number;
  shaders: boolean;
  minGb: number;
  recMinGb: number;
  recMaxGb: number;
  systemGb: number;
  capped: boolean;
  warnAboveGb: number | null;
}
export const diagnoseInstance = (instanceId: string) => invoke<Analysis>("diagnose_instance", { instanceId });
export const buildAiPrompt = (instanceId: string, settings: Settings) => invoke<string>("build_ai_prompt", { instanceId, settings });
export const findModRepair = (instanceId: string, modId: string, required: string | null, kind: "install" | "update") =>
  invoke<RepairPlan>("find_mod_repair", { instanceId, modId, required, kind });
export const applyModRepair = (instanceId: string, candidate: RepairCandidate) => invoke<RepairResult>("apply_mod_repair", { instanceId, candidate });
export const ramAdvice = (instanceId: string) => invoke<RamAdvice>("ram_advice", { instanceId });
export const applyGlobalGame = (settings: Settings, instanceId: string | null) => invoke<number>("apply_global_game", { settings, instanceId });

// ---- rc.6: analiza sprzętu, zgłaszanie błędów ----
export interface Hardware {
  cpuName: string;
  cpuCores: number;
  ramGb: number;
  gpuName: string | null;
  vramMb: number | null;
  gpuIntegrated: boolean;
}
export interface HardwareRecommendation {
  tier: "low" | "mid" | "high";
  renderDistance: number;
  fov: number;
  maxFps: number;
  soundMaster: number;
  soundMusic: number;
  guiScale: number;
}
export interface HardwareAnalysis {
  hardware: Hardware;
  recommendation: HardwareRecommendation;
}
export const analyzeHardware = () => invoke<HardwareAnalysis>("analyze_hardware");
/** Adres `issues/new` z wypełnionym, zanonimizowanym podsumowaniem; `logUrl` – log udostępniony (za zgodą) na mclo.gs. */
export const buildIssueUrl = (instanceId: string, settings: Settings, logUrl: string | null) => invoke<string>("build_issue_url", { instanceId, settings, logUrl });
