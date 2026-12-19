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
}

const QueueContext = createContext<Ctx | null>(null);

/** Seryjna kolejka pobierań/instalacji. `externalBusy` wstrzymuje start następnego zadania (np. instalacja gry). */
export function QueueProvider({
  externalBusy,
  onTaskStart,
  onTaskDone,
  children,
}: {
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
    const next = tasks.find((t) => t.status === "queued");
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
  }, [tasks, externalBusy, onTaskStart]);

  const value = useMemo(() => ({ tasks, enqueue }), [tasks, enqueue]);
  return <QueueContext.Provider value={value}>{children}</QueueContext.Provider>;
}

export function useQueue(): Ctx {
  const ctx = useContext(QueueContext);
  if (!ctx) throw new Error("useQueue poza QueueProvider");
  return ctx;
}
