import { useEffect, useRef, useState } from "react";
import * as api from "../api";
import { headComposite, paintHead } from "../headRender";

const fetched = new Map<string, string>();

/**
 * Głowa gracza (twarz + hat) renderowana na canvasie 2D z tekstury skina.
 * Skin: oficjalne API Mojang po UUID (cache na dysku), a przy braku odpowiedzi adres zapisany w koncie.
 * Klucz cache = UUID + hash zawartości skina; bez poprawnej tekstury pokazujemy awatar-literę.
 */
export default function SkinHead({ account, name, size = 30, className = "" }: { account: { uuid: string; skinUrl?: string | null } | null; name: string; size?: number; className?: string }) {
  const uuid = account?.uuid ?? "";
  const skinUrl = account?.skinUrl ?? "";
  const [tile, setTile] = useState<HTMLCanvasElement | null>(null);
  const ref = useRef<HTMLCanvasElement>(null);
  const [dpr, setDpr] = useState(() => window.devicePixelRatio || 1);

  useEffect(() => {
    const mq = window.matchMedia(`(resolution: ${dpr}dppx)`);
    const on = () => setDpr(window.devicePixelRatio || 1);
    mq.addEventListener("change", on);
    return () => mq.removeEventListener("change", on);
  }, [dpr]);

  useEffect(() => {
    let off = false;
    setTile(null);
    if (!uuid || !skinUrl) return;
    (async () => {
      const k = `${uuid}|${skinUrl}`;
      let data = fetched.get(k) ?? (await api.profileSkin(uuid).catch(() => null))?.dataUrl ?? null;
      if (!data) data = await api.msSkin(skinUrl).catch(() => null);
      if (!data) return;
      const t = await headComposite({ uuid, data });
      if (t) fetched.set(k, data);
      if (!off) setTile(t);
    })();
    return () => {
      off = true;
    };
  }, [uuid, skinUrl]);

  useEffect(() => {
    if (tile && ref.current) paintHead(ref.current, tile, Math.max(8, Math.round(size * dpr)));
  }, [tile, size, dpr]);

  if (tile) return <canvas ref={ref} className={`skin-head ${className}`} style={{ width: size, height: size }} aria-hidden="true" />;
  return (
    <div className={`avatar ${className}`} style={{ width: size, height: size, fontSize: size * 0.43 }}>
      {(name[0] ?? "?").toUpperCase()}
    </div>
  );
}

