import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Check, ChevronDown, Globe } from "lucide-react";
import { flagFor } from "../flags";

export interface LangOpt {
  code: string;
  name: string;
  external?: boolean;
}

function Flag({ code }: { code: string }) {
  const f = code ? flagFor(code) : null;
  return <span className="lp-flag" aria-hidden="true">{f ?? <Globe size={15} />}</span>;
}

/**
 * Wybór języka z flagami: przycisk + panel (popover) z siatką języków.
 * Klawiatura: strzałki/Home/End – nawigacja, Enter/Spacja – wybór, Esc – zamknięcie; klik poza panelem zamyka.
 * `autoLabel` dodaje na początku pozycję „automatycznie” (kod pusty).
 */
export default function LanguagePicker({ value, languages, autoLabel, onChange }: { value: string; languages: LangOpt[]; autoLabel?: string; onChange: (code: string) => void }) {
  const opts: LangOpt[] = autoLabel !== undefined ? [{ code: "", name: autoLabel }, ...languages] : languages;
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const [pos, setPos] = useState<{ left: number; top: number; width: number; maxH: number } | null>(null);
  const btn = useRef<HTMLButtonElement>(null);
  const pop = useRef<HTMLDivElement>(null);
  const id = useId();
  const cur = opts.find((o) => o.code === value) ?? opts[0];

  const place = () => {
    const r = btn.current?.getBoundingClientRect();
    if (!r) return;
    const width = Math.min(Math.max(r.width, 360), window.innerWidth - 16);
    const left = Math.max(8, Math.min(r.left, window.innerWidth - width - 8));
    const below = window.innerHeight - r.bottom - 12;
    const above = r.top - 12;
    const up = below < 240 && above > below;
    const maxH = Math.max(160, Math.min(380, up ? above : below));
    setPos({ left, width, maxH, top: up ? Math.max(8, r.top - 6 - maxH) : r.bottom + 6 });
  };

  useLayoutEffect(() => {
    if (!open) return;
    place();
    setActive(Math.max(0, opts.findIndex((o) => o.code === value)));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const down = (e: MouseEvent) => {
      const n = e.target as Node;
      if (!pop.current?.contains(n) && !btn.current?.contains(n)) setOpen(false);
    };
    const close = () => setOpen(false);
    document.addEventListener("mousedown", down);
    window.addEventListener("resize", close);
    window.addEventListener("blur", close);
    return () => {
      document.removeEventListener("mousedown", down);
      window.removeEventListener("resize", close);
      window.removeEventListener("blur", close);
    };
  }, [open]);

  useEffect(() => {
    if (open) pop.current?.querySelector<HTMLElement>(`[data-i="${active}"]`)?.scrollIntoView({ block: "nearest" });
  }, [active, open]);

  const pick = (code: string) => {
    setOpen(false);
    btn.current?.focus();
    if (code !== value) onChange(code);
  };

  const key = (e: React.KeyboardEvent) => {
    if (!open) {
      if (e.key === "ArrowDown" || e.key === "ArrowUp" || e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        setOpen(true);
      }
      return;
    }
    const cols = 2;
    const n = opts.length;
    const go = (i: number) => setActive(Math.max(0, Math.min(n - 1, i)));
    switch (e.key) {
      case "Escape":
        e.preventDefault();
        setOpen(false);
        break;
      case "ArrowDown": e.preventDefault(); go(active + cols); break;
      case "ArrowUp": e.preventDefault(); go(active - cols); break;
      case "ArrowRight": e.preventDefault(); go(active + 1); break;
      case "ArrowLeft": e.preventDefault(); go(active - 1); break;
      case "Home": e.preventDefault(); go(0); break;
      case "End": e.preventDefault(); go(n - 1); break;
      case "Enter":
      case " ":
        e.preventDefault();
        if (opts[active]) pick(opts[active].code);
        break;
      case "Tab":
        setOpen(false);
        break;
    }
  };

  return (
    <>
      <button ref={btn} type="button" className="lp-btn" aria-haspopup="listbox" aria-expanded={open} aria-controls={id} onClick={() => setOpen((o) => !o)} onKeyDown={key}>
        <Flag code={cur?.code ?? ""} />
        <span className="lp-name">{cur?.name}{cur?.code ? <small className="muted"> ({cur.code})</small> : null}</span>
        <ChevronDown size={15} className={`lp-chev ${open ? "up" : ""}`} />
      </button>
      {open && pos &&
        createPortal(
          <div ref={pop} id={id} className="lp-pop" role="listbox" style={{ left: pos.left, top: pos.top, width: pos.width, maxHeight: pos.maxH }} aria-activedescendant={`${id}-${active}`}>
            {opts.map((o, i) => (
              <button
                key={o.code || "auto"}
                id={`${id}-${i}`}
                data-i={i}
                type="button"
                role="option"
                aria-selected={o.code === value}
                tabIndex={-1}
                className={`lp-opt ${i === active ? "active" : ""} ${o.code === value ? "on" : ""}`}
                onMouseEnter={() => setActive(i)}
                onClick={() => pick(o.code)}
              >
                <Flag code={o.code} />
                <span className="lp-name" title={o.name}>{o.name}{o.external ? " ★" : ""}</span>
                {o.code && <small className="muted lp-code">{o.code}</small>}
                {o.code === value && <Check size={14} className="lp-check" />}
              </button>
            ))}
          </div>,
          document.body,
        )}
    </>
  );
}
