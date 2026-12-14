import { useEffect, useRef, useState } from "react";
import * as api from "../api";

const cache = new Map<string, string>();

/** Głowa gracza wycięta z tekstury skina (twarz + nakładka), z awatarem-literą jako zapasem. */
export default function SkinHead({ account, name, size = 30, className = "" }: { account: { uuid: string; skinUrl?: string | null } | null; name: string; size?: number; className?: string }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const [ready, setReady] = useState(false);
  const key = account ? `${account.uuid}|${account.skinUrl ?? ""}` : "";

  useEffect(() => {
    let cancelled = false;
    setReady(false);
    if (!account?.skinUrl) return;
    const load = async () => {
      let src = cache.get(key);
      if (!src) {
        src = (await api.msSkin(account.skinUrl).catch(() => null)) ?? undefined;
        if (src) cache.set(key, src);
      }
      if (!src || cancelled) return;
      const img = new Image();
      img.onload = () => {
        const c = ref.current;
        const ctx = c?.getContext("2d");
        if (!c || !ctx || cancelled) return;
        ctx.imageSmoothingEnabled = false;
        ctx.clearRect(0, 0, size, size);
        ctx.drawImage(img, 8, 8, 8, 8, 0, 0, size, size);
        if (img.height >= 16) ctx.drawImage(img, 40, 8, 8, 8, 0, 0, size, size);
        setReady(true);
      };
      img.src = src;
    };
    load();
    return () => {
      cancelled = true;
    };
  }, [key, size, account?.skinUrl]);

  return (
    <>
      {account?.skinUrl && <canvas ref={ref} width={size} height={size} className={`avatar head ${className}`} style={{ width: size, height: size, display: ready ? "block" : "none" }} />}
      {!ready && (
        <div className={`avatar ${className}`} style={{ width: size, height: size, fontSize: size * 0.43 }}>
          {(name[0] ?? "?").toUpperCase()}
        </div>
      )}
    </>
  );
}
