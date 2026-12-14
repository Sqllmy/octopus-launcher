import { useSyncExternalStore } from "react";
import { isPermissionGranted, requestPermission, sendNotification } from "@tauri-apps/plugin-notification";

export type NotifCategory = "launcherUpdate" | "modUpdates" | "downloads" | "errors";
export interface NotifAction {
  label: string;
  /** "url" – otwiera adres https; "nav" – przechodzi do zakładki/sekcji aplikacji. */
  kind: "url" | "nav";
  target: string;
}
export interface Notif {
  id: number;
  category: NotifCategory;
  level: "info" | "success" | "error" | "update";
  title: string;
  body?: string;
  ts: number;
  read: boolean;
  key?: string;
  action?: NotifAction;
}

const STORE_KEY = "octopus.notifications";
const MAX = 50;

let items: Notif[] = (() => {
  try {
    const v = JSON.parse(localStorage.getItem(STORE_KEY) ?? "[]");
    return Array.isArray(v) ? v.slice(0, MAX) : [];
  } catch {
    return [];
  }
})();
let nextId = items.reduce((m, n) => Math.max(m, n.id), 0) + 1;
let config: { enabled: Record<NotifCategory, boolean>; system: boolean } = {
  enabled: { launcherUpdate: true, modUpdates: true, downloads: true, errors: true },
  system: false,
};
const listeners = new Set<() => void>();

function commit(next: Notif[]) {
  items = next;
  try {
    localStorage.setItem(STORE_KEY, JSON.stringify(items));
  } catch {
    /* brak localStorage */
  }
  listeners.forEach((l) => l());
}

export function configureNotifications(c: typeof config) {
  config = c;
}

async function system(title: string, body?: string) {
  try {
    let ok = await isPermissionGranted();
    if (!ok) ok = (await requestPermission()) === "granted";
    if (ok) sendNotification({ title, body });
  } catch {
    /* powiadomienia systemowe niedostępne */
  }
}

/** Dodaje powiadomienie (o ile kategoria jest włączona). `key` zapobiega duplikatom tego samego zdarzenia. */
export function notify(n: Omit<Notif, "id" | "ts" | "read">) {
  if (!config.enabled[n.category]) return;
  if (n.key && items.some((i) => i.key === n.key)) return;
  commit([{ ...n, id: nextId++, ts: Date.now(), read: false }, ...items].slice(0, MAX));
  if (config.system) void system(n.title, n.body);
}

export const markAllRead = () => commit(items.map((i) => ({ ...i, read: true })));
export const dismiss = (id: number) => commit(items.filter((i) => i.id !== id));
export const clearAll = () => commit([]);
/** Pozwala ponownie powiadomić o zdarzeniu o danym kluczu (np. po wykonaniu aktualizacji). */
export const forgetKey = (key: string) => commit(items.filter((i) => i.key !== key));

export function useNotifications() {
  const list = useSyncExternalStore(
    (cb) => {
      listeners.add(cb);
      return () => listeners.delete(cb);
    },
    () => items,
  );
  return { list, unread: list.filter((i) => !i.read).length };
}

/** Prośba o przejście do zakładki/sekcji (obsługuje ją App). */
export const navigate = (target: string) => window.dispatchEvent(new CustomEvent("octopus:nav", { detail: target }));
