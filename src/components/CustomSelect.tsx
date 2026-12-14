import { Children, isValidElement, useEffect, useId, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { Check, ChevronDown } from "lucide-react";

interface Opt {
  value: string;
  label: string;
  disabled: boolean;
}

function text(n: ReactNode): string {
  if (n == null || typeof n === "boolean") return "";
  if (typeof n === "string" || typeof n === "number") return String(n);
  if (Array.isArray(n)) return n.map(text).join("");
  if (isValidElement(n)) return text((n.props as { children?: ReactNode }).children);
  return "";
}

/**
 * Własna lista rozwijana (zamiennik natywnego `<select>`): przyjmuje te same dzieci `<option>`,
 * a `onChange` dostaje `{ target: { value } }`, więc istniejące handlery działają bez zmian.
 * Lista renderowana jest przez Portal w `document.body`, z korektą pozycji i obsługą klawiatury.
 */
export default function CustomSelect({
  value,
  onChange,
  children,
  className,
  title,
  disabled,
  placeholder,
}: {
  value: string;
  onChange: (e: { target: { value: string } }) => void;
  children?: ReactNode;
  className?: string;
  title?: string;
  disabled?: boolean;
  placeholder?: string;
}) {
  const options = useMemo<Opt[]>(
    () =>
      Children.toArray(children)
        .filter(isValidElement)
        .map((c) => {
          const p = c.props as { value?: string | number; children?: ReactNode; disabled?: boolean };
          const label = text(p.children);
          return { value: String(p.value ?? label), label, disabled: !!p.disabled };
        }),
    [children],
  );
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const [pos, setPos] = useState<{ left: number; top: number; width: number; maxH: number } | null>(null);
  const btnRef = useRef<HTMLButtonElement>(null);
  const popRef = useRef<HTMLDivElement>(null);
  const id = useId();
  const selected = options.findIndex((o) => o.value === value);

  const place = () => {
    const b = btnRef.current?.getBoundingClientRect();
    if (!b) return;
    const m = 8;
    const want = Math.min(popRef.current?.scrollHeight ?? 260, 320);
    const below = window.innerHeight - b.bottom - m - 4;
    const above = b.top - m - 4;
    const up = below < want && above > below;
    const maxH = Math.max(120, Math.min(320, up ? above : below));
    const h = Math.min(want, maxH);
    const width = Math.max(b.width, 160);
    setPos({
      left: Math.min(Math.max(m, b.left), window.innerWidth - width - m),
      top: up ? b.top - h - 4 : b.bottom + 4,
      width,
      maxH,
    });
  };

  const close = () => setOpen(false);
  const choose = (i: number) => {
    const o = options[i];
    if (!o || o.disabled) return;
    if (o.value !== value) onChange({ target: { value: o.value } });
    setOpen(false);
    btnRef.current?.focus();
  };
  const move = (from: number, dir: 1 | -1) => {
    for (let i = from + dir; i >= 0 && i < options.length; i += dir) if (!options[i].disabled) return i;
    return from;
  };

  useLayoutEffect(() => {
    if (open) place();
    else setPos(null);
  }, [open, options.length]);

  useEffect(() => {
    if (!open) return;
    setActive(Math.max(0, selected));
    const down = (e: MouseEvent) => {
      const n = e.target as Node;
      if (!popRef.current?.contains(n) && !btnRef.current?.contains(n)) close();
    };
    const scroll = (e: Event) => {
      if (!popRef.current?.contains(e.target as Node)) close();
    };
    document.addEventListener("mousedown", down);
    window.addEventListener("resize", place);
    window.addEventListener("scroll", scroll, true);
    return () => {
      document.removeEventListener("mousedown", down);
      window.removeEventListener("resize", place);
      window.removeEventListener("scroll", scroll, true);
    };
  }, [open]);

  useEffect(() => {
    if (open) popRef.current?.querySelector<HTMLElement>(`[data-i="${active}"]`)?.scrollIntoView({ block: "nearest" });
  }, [active, open, pos]);

  const onKey = (e: React.KeyboardEvent) => {
    if (disabled) return;
    if (!open) {
      if (["ArrowDown", "ArrowUp", "Enter", " "].includes(e.key)) {
        e.preventDefault();
        setOpen(true);
      }
      return;
    }
    switch (e.key) {
      case "Escape":
        e.preventDefault();
        e.stopPropagation();
        close();
        break;
      case "ArrowDown":
        e.preventDefault();
        setActive((a) => move(a, 1));
        break;
      case "ArrowUp":
        e.preventDefault();
        setActive((a) => move(a, -1));
        break;
      case "Home":
        e.preventDefault();
        setActive(move(-1, 1));
        break;
      case "End":
        e.preventDefault();
        setActive(move(options.length, -1));
        break;
      case "Enter":
      case " ":
        e.preventDefault();
        choose(active);
        break;
      case "Tab":
        close();
        break;
      default:
        if (e.key.length === 1) {
          const k = e.key.toLowerCase();
          const i = options.findIndex((o, idx) => idx > active && !o.disabled && o.label.toLowerCase().startsWith(k));
          const j = i >= 0 ? i : options.findIndex((o) => !o.disabled && o.label.toLowerCase().startsWith(k));
          if (j >= 0) setActive(j);
        }
    }
  };

  const label = selected >= 0 ? options[selected].label : placeholder ?? "";

  return (
    <>
      <button
        ref={btnRef}
        type="button"
        role="combobox"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={id}
        title={title}
        disabled={disabled}
        className={`cs-btn ${open ? "open" : ""} ${className ?? ""}`}
        onClick={() => setOpen((o) => !o)}
        onKeyDown={onKey}
      >
        <span className="cs-label">{label}</span>
        <ChevronDown size={16} className="cs-chev" />
      </button>
      {open &&
        createPortal(
          <div
            ref={popRef}
            id={id}
            role="listbox"
            className="cs-pop"
            style={{ left: pos?.left ?? 0, top: pos?.top ?? 0, width: pos?.width, maxHeight: pos?.maxH, visibility: pos ? "visible" : "hidden" }}
            onClick={(e) => e.stopPropagation()}
          >
            {options.map((o, i) => (
              <div
                key={`${o.value}:${i}`}
                data-i={i}
                role="option"
                aria-selected={i === selected}
                aria-disabled={o.disabled}
                className={`cs-opt ${i === active ? "active" : ""} ${i === selected ? "sel" : ""} ${o.disabled ? "off" : ""}`}
                onMouseEnter={() => !o.disabled && setActive(i)}
                onClick={() => choose(i)}
              >
                <span className="cs-label">{o.label}</span>
                {i === selected && <Check size={15} className="cs-check" />}
              </div>
            ))}
          </div>,
          document.body,
        )}
    </>
  );
}
