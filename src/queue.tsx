import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";

export interface QueueTask {
  id: number;
  title: string;
  status: "queued" | "running";
}

interface Job<T = unknown> {
  title: string;
  run: () => Promise<T>;
  onStart?: () => void;
  resolve: (v: T) => void;
  reject: (e: unknown) => void;
}

interface Ctx {
  tasks: QueueTask[];
  /** Dodaje zadanie do kolejki (wykonywane po kolei); zwraca wynik, gdy zadanie się zakończy. */
  enqueue: <T>(job: { title: string; run: () => Promise<T>; onStart?: () => void }) => Promise<T>;
  /** Przesuwa oczekujące zadanie o `delta` miejsc wśród oczekujących (uruchomione zadanie się nie rusza). */
  move: (id: number, delta: -1 | 1) => void;
}

const QueueContext = createContext<Ctx | null>(null);

/** Seryjna kolejka pobierań/instalacji. `externalBusy` wstrzymuje start następnego zadania (np. instalacja gry). */
export function QueueProvider({
  mode = "fifo",
  externalBusy,
  onTaskStart,
  onTaskDone,
  children,
}: {
  /** "fifo" – w kolejności dodania; "lifo" – najnowsze zadanie najpierw. */
  mode?: "fifo" | "lifo";
  externalBusy: boolean;
  onTaskStart?: () => void;
  /** Wywoływane po zakończeniu zadania (sukces lub błąd). */
  onTaskDone?: (title: string, error: string | null) => void;
  children: ReactNode;
}) {
  const doneRef = useRef(onTaskDone);
  doneRef.current = onTaskDone;
  const [tasks, setTasks] = useState<QueueTask[]>([]);
  const jobs = useRef(new Map<number, Job>());
  const nextId = useRef(1);
  const running = useRef(false);

  const enqueue = useCallback<Ctx["enqueue"]>((j) => {
    return new Promise((resolve, reject) => {
      const id = nextId.current++;
      jobs.current.set(id, { ...j, resolve: resolve as (v: unknown) => void, reject });
      setTasks((l) => [...l, { id, title: j.title, status: "queued" }]);
    });
  }, []);

  useEffect(() => {
    if (running.current || externalBusy) return;
    const queued = tasks.filter((t) => t.status === "queued");
    const next = mode === "lifo" ? queued[queued.length - 1] : queued[0];
    if (!next) return;
    const job = jobs.current.get(next.id);
    if (!job) return;
    running.current = true;
    setTasks((l) => l.map((t) => (t.id === next.id ? { ...t, status: "running" } : t)));
    onTaskStart?.();
    job.onStart?.();
    // `run` mogło rzucić synchronicznie – bez opakowania flaga `running` zostałaby zajęta na stałe
    Promise.resolve()
      .then(() => job.run())
      .then(
        (r) => {
          doneRef.current?.(job.title, null);
          job.resolve(r);
        },
        (e) => {
          doneRef.current?.(job.title, String(e));
          job.reject(e);
        },
      )
      .finally(() => {
        jobs.current.delete(next.id);
        running.current = false;
        setTasks((l) => l.filter((t) => t.id !== next.id));
      });
  }, [tasks, externalBusy, onTaskStart, mode]);

  // zmiana kolejności działa wyłącznie na stanie `tasks` (funkcyjna aktualizacja), a flaga `running`
  // i wybór kolejnego zadania zostają w efekcie – więc przestawianie w trakcie pracy nie wprowadza wyścigów
  const move = useCallback<Ctx["move"]>((id, delta) => {
    setTasks((l) => {
      const idxs = l.flatMap((t, i) => (t.status === "queued" ? [i] : []));
      const pos = idxs.findIndex((i) => l[i].id === id);
      const to = pos + delta;
      if (pos < 0 || to < 0 || to >= idxs.length) return l;
      const out = [...l];
      [out[idxs[pos]], out[idxs[to]]] = [out[idxs[to]], out[idxs[pos]]];
      return out;
    });
  }, []);

  const value = useMemo(() => ({ tasks, enqueue, move }), [tasks, enqueue, move]);
  return <QueueContext.Provider value={value}>{children}</QueueContext.Provider>;
}

export function useQueue(): Ctx {
  const ctx = useContext(QueueContext);
  if (!ctx) throw new Error("useQueue poza QueueProvider");
  return ctx;
}
