import { useCallback, useEffect, useRef, useState } from "react";
import { Check } from "lucide-react";

/** Krótki komunikat (toast) w prawym dolnym rogu widoku; znika sam. */
export function useToast() {
  const [msg, setMsg] = useState<{ text: string; error: boolean } | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const show = useCallback((text: string, error = false) => {
    window.clearTimeout(timer.current);
    setMsg({ text, error });
    timer.current = window.setTimeout(() => setMsg(null), error ? 6000 : 3200);
  }, []);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const node = msg ? (
    <div className={`media-toast ${msg.error ? "err" : ""}`} role="status">
      {!msg.error && <Check size={15} />}
      <span>{msg.text}</span>
    </div>
  ) : null;
  return { show, node };
}
