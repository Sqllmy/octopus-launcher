import { useCallback, useEffect, useRef, useState } from "react";
import * as api from "./api";
import type { InstanceGroups } from "./api";

const EMPTY: InstanceGroups = { groups: [], assign: {}, starred: [], notes: {}, collapsedBuiltin: [] };

/** Grupy, ulubione i notatki instancji (zapis na dysku, z lekkim opóźnieniem przy częstych zmianach). */
export function useInstanceGroups() {
  const [data, setData] = useState<InstanceGroups>(EMPTY);
  const [loaded, setLoaded] = useState(false);
  const timer = useRef<number>(0);
  const latest = useRef<InstanceGroups>(EMPTY);

  useEffect(() => {
    api
      .instanceGroups()
      .then((g) => {
        latest.current = g;
        setData(g);
      })
      .catch(() => {})
      .finally(() => setLoaded(true));
  }, []);

  const save = useCallback((next: InstanceGroups, delay = 0) => {
    latest.current = next;
    setData(next);
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => api.instanceGroupsSet(latest.current).catch(() => {}), delay);
  }, []);

  useEffect(
    () => () => {
      window.clearTimeout(timer.current);
    },
    [],
  );

  const update = useCallback((fn: (g: InstanceGroups) => InstanceGroups, delay = 0) => save(fn(latest.current), delay), [save]);
  return { data, loaded, update };
}
