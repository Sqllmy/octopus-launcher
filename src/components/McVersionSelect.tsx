import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Check, ChevronDown, Search } from "lucide-react";
import type { VersionEntry } from "../api";
import { useTranslation } from "../i18n";

const POPULAR_LINES = 6;
/** Wersje, które społeczność nadal najczęściej wybiera (pokazywane zaraz po najnowszych). */
const CLASSICS = ["1.21.1", "1.20.1", "1.19.2", "1.18.2", "1.16.5", "1.12.2"];

function key(v: string): number[] {
  return v.split(/[^0-9]+/).filter(Boolean).map(Number);
}
/** Porównanie malejące po numerze wersji (nowsze pierwsze, 1.2.1 na samym końcu). */
function cmpDesc(a: string, b: string): number {
  const [x, y] = [key(a), key(b)];
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    const d = (y[i] ?? 0) - (x[i] ?? 0);
    if (d) return d;
  }
  return 0;
}

/** Lista wersji Minecrafta: najpopularniejsze (najnowsze wydanie z każdej linii), wyszukiwarka i opcjonalne snapshoty. */
export default function McVersionSelect({
  versions,
  value,
  onChange,
  emptyLabel,
  className = "",
  title,
}: {
  versions: VersionEntry[];
  value: string;
  onChange: (v: string) => void;
  /** Etykieta pozycji „brak wyboru” (np. „Dowolna” albo „Z instancji (1.20.1)”). */
  emptyLabel: string;
  className?: string;
  title?: string;
}) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const [q, setQ] = useState("");
  const [snaps, setSnaps] = useState(false);
  const [pos, setPos] = useState<{ left: number; top: number; width: number; maxH: number } | null>(null);
  const btn = useRef<HTMLButtonElement>(null);
  const pop = useRef<HTMLDivElement>(null);

  const { popular, releases, snapshots } = useMemo(() => {
    const rel = versions.filter((v) => v.type === "release").map((v) => v.id).sort(cmpDesc);
    const seen = new Set<string>();
    const pop: string[] = [];
    for (const id of rel) {
      const line = id.split(".").slice(0, 2).join(".");
      if (!seen.has(line)) {
        seen.add(line);
        pop.push(id);
      }
      if (pop.length >= POPULAR_LINES) break;
    }
    for (const c of CLASSICS) if (rel.includes(c) && !pop.includes(c)) pop.push(c);
    pop.sort(cmpDesc);
    return { popular: pop, releases: rel, snapshots: versions.filter((v) => v.type === "snapshot").map((v) => v.id) };
  }, [versions]);

  const needle = q.trim().toLowerCase();
  const match = (id: string) => !needle || id.toLowerCase().includes(needle);

  const place = () => {
    const r = btn.current?.getBoundingClientRect();
    if (!r) return;
    const below = window.innerHeight - r.bottom - 12;
    const maxH = Math.max(220, Math.min(380, below > 240 ? below : r.top - 12));
    const top = below > 240 ? r.bottom + 6 : Math.max(8, r.top - maxH - 6);
    setPos({ left: Math.min(r.left, window.innerWidth - 260), top, width: Math.max(r.width, 240), maxH });
  };
  useLayoutEffect(() => {
    if (open) place();
  }, [open]);
  useEffect(() => {
    if (!open) return;
    const down = (e: MouseEvent) => {
      const n = e.target as Node;
      if (!pop.current?.contains(n) && !btn.current?.contains(n)) setOpen(false);
    };
    const key = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    document.addEventListener("mousedown", down);
    document.addEventListener("keydown", key);
    window.addEventListener("resize", place);
    return () => {
      document.removeEventListener("mousedown", down);
      document.removeEventListener("keydown", key);
      window.removeEventListener("resize", place);
    };
  }, [open]);

  const pick = (v: string) => {
    onChange(v);
    setOpen(false);
    setQ("");
  };
  const row = (id: string, label = id) => (
    <button key={id || "_"} className={`mv-row ${value === id ? "on" : ""}`} onClick={() => pick(id)}>
      <span>{label}</span>
      {value === id && <Check size={14} />}
    </button>
  );
  const group = (name: string, ids: string[]) => {
    const list = ids.filter(match);
    return list.length === 0 ? null : (
      <div className="mv-group" key={name}>
        <div className="mv-title">{name}</div>
        {list.map((id) => row(id))}
      </div>
    );
  };

  return (
    <>
      <button ref={btn} type="button" className={`cs-btn mv-btn ${className}`} title={title} onClick={() => setOpen((o) => !o)} aria-haspopup="listbox" aria-expanded={open}>
        <span className="cs-label">{value || emptyLabel}</span>
        <ChevronDown size={15} className="ic" />
      </button>
      {open &&
        createPortal(
          <div ref={pop} className="mv-pop glass" style={{ left: pos?.left ?? 0, top: pos?.top ?? 0, width: pos?.width ?? 240, maxHeight: pos?.maxH ?? 320, visibility: pos ? "visible" : "hidden" }}>
            <label className="mv-search">
              <Search size={14} className="ic" />
              <input autoFocus value={q} placeholder={t("mc.search")} spellCheck={false} onChange={(e) => setQ(e.target.value)} />
            </label>
            <div className="mv-list">
              {!needle && row("", emptyLabel)}
              {!needle && group(t("mc.popular"), popular)}
              {group(t("mc.allReleases"), releases)}
              {snaps && group(t("mc.snapshots"), snapshots)}
              {needle && releases.filter(match).length === 0 && !(snaps && snapshots.some(match)) && <div className="muted small mv-none">{t("browse.noResults")}</div>}
            </div>
            <label className="check mv-snap">
              <input type="checkbox" checked={snaps} onChange={(e) => setSnaps(e.target.checked)} />
              {t("mc.showSnapshots")}
            </label>
          </div>,
          document.body,
        )}
    </>
  );
}
