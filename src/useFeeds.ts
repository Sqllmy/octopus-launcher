import { useCallback, useEffect, useRef, useState } from "react";
import * as api from "./api";
import type { Roadmap } from "./api";
import { notify } from "./notifications";

type Kind = "changelog" | "news";
const CHECK_EVERY = 30 * 60 * 1000;

/**
 * Śledzi nowe wpisy Dziennika zmian i News z Trello: przy nowej karcie na górze listy
 * (inna niż ostatnio obejrzana) dodaje powiadomienie i znacznik nieprzeczytanych do czasu otwarcia zakładki.
 * Pierwsze uruchomienie tylko zapamiętuje stan, żeby nie zasypywać nowego użytkownika.
 */
export function useFeeds(tab: string, t: (key: string, vars?: Record<string, string | number>) => string) {
  const [unread, setUnread] = useState<Record<Kind, boolean>>({ changelog: false, news: false });
  const top = useRef<Record<Kind, string>>({ changelog: "", news: "" });
  const seen = useRef<Record<Kind, string> | null>(null);
  const tabRef = useRef(tab);
  const tRef = useRef(t);
  tabRef.current = tab;
  tRef.current = t;

  const markSeen = useCallback((kind: Kind) => {
    const id = top.current[kind];
    if (id && seen.current && seen.current[kind] !== id) {
      seen.current[kind] = id;
      api.feedMarkSeen(kind, id).catch(() => {});
    }
    setUnread((u) => (u[kind] ? { ...u, [kind]: false } : u));
  }, []);

  const process = useCallback(
    async (data: Roadmap) => {
      if (!seen.current) seen.current = await api.feedSeen().catch(() => ({ changelog: "", news: "" }));
      for (const kind of ["changelog", "news"] as const) {
        const entry = kind === "changelog" ? data.changelog[0] : data.news[0];
        top.current[kind] = entry?.id ?? "";
        if (!entry) continue;
        if (!seen.current[kind]) {
          markSeen(kind); // pierwsze uruchomienie: zapamiętaj bez powiadamiania
        } else if (entry.id !== seen.current[kind]) {
          if (tabRef.current === kind) {
            markSeen(kind);
          } else {
            setUnread((u) => ({ ...u, [kind]: true }));
            const title = "version" in entry ? entry.version : entry.title;
            notify({
              category: "launcherUpdate",
              level: "info",
              key: `feed:${kind}:${entry.id}`,
              title: tRef.current(kind === "changelog" ? "notif.newChangelog" : "notif.newNews", { title }),
              action: { label: tRef.current("notif.show"), kind: "nav", target: kind },
            });
          }
        }
      }
    },
    [markSeen],
  );

  useEffect(() => {
    const off = api.onRoadmap((d) => void process(d));
    const first = setTimeout(() => void api.getRoadmap(false).catch(() => {}), 4000);
    const timer = setInterval(() => void api.getRoadmap(false).catch(() => {}), CHECK_EVERY);
    return () => {
      off();
      clearTimeout(first);
      clearInterval(timer);
    };
  }, [process]);

  useEffect(() => {
    if (tab === "changelog" || tab === "news") markSeen(tab);
  }, [tab, markSeen]);

  return unread;
}
