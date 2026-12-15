import { useEffect, useState } from "react";
import * as api from "../api";
import Head3D from "./Head3D";

const cache = new Map<string, string>();

/**
 * Głowa gracza 3D z tekstury skina. Skin pochodzi z oficjalnego API Mojang (po UUID, z cache na dysku),
 * a przy braku odpowiedzi z adresu zapisanego w koncie; bez tekstury pokazujemy awatar-literę.
 */
export default function SkinHead({ account, name, size = 30, className = "" }: { account: { uuid: string; skinUrl?: string | null } | null; name: string; size?: number; className?: string }) {
  const key = account?.skinUrl ? `${account.uuid}|${account.skinUrl}` : "";
  const [src, setSrc] = useState<string | null>(() => cache.get(key) ?? null);

  useEffect(() => {
    let cancelled = false;
    if (!account || !key) {
      setSrc(null);
      return;
    }
    const hit = cache.get(key);
    if (hit) {
      setSrc(hit);
      return;
    }
    setSrc(null);
    (async () => {
      let data = (await api.profileSkin(account.uuid).catch(() => null))?.dataUrl ?? null;
      if (!data && account.skinUrl) data = await api.msSkin(account.skinUrl).catch(() => null);
      if (data) cache.set(key, data);
      if (!cancelled) setSrc(data);
    })();
    return () => {
      cancelled = true;
    };
  }, [key, account]);

  if (src) return <Head3D src={src} size={size} className={className} />;
  return (
    <div className={`avatar ${className}`} style={{ width: size, height: size, fontSize: size * 0.43 }}>
      {(name[0] ?? "?").toUpperCase()}
    </div>
  );
}
