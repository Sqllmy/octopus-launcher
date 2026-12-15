import { useEffect, useState } from "react";
import * as api from "./api";

export type SkinState = {
  status: "loading" | "ready" | "none";
  data: string | null;
  variant: "classic" | "slim" | null;
  cape: string | null;
};

const NONE: SkinState = { status: "none", data: null, variant: null, cape: null };

type Acc = { uuid: string; kind: string; skinUrl?: string | null; capeUrl?: string | null } | null;

/**
 * Tekstura skina i peleryna konta jako data URL (ładowane przez backend, więc bez CORS w WebGL).
 * Kolejność: API sesji Mojang po UUID (z kopią na dysku) → zapisany adres tekstury konta.
 * `nonce` wymusza świeże pobranie (np. po „Odśwież dane konta”).
 */
export function useAccountSkin(account: Acc, nonce = 0): SkinState {
  const [state, setState] = useState<SkinState>(NONE);
  const uuid = account?.uuid;
  const kind = account?.kind;
  const skinUrl = account?.skinUrl;
  const capeUrl = account?.capeUrl;

  useEffect(() => {
    let off = false;
    if (!uuid || kind !== "microsoft") {
      setState(NONE);
      return;
    }
    setState({ ...NONE, status: "loading" });
    (async () => {
      let data: string | null = null;
      let variant: "classic" | "slim" | null = null;
      const tex = await api.profileSkin(uuid, nonce > 0).catch(() => null);
      if (tex?.dataUrl) {
        data = tex.dataUrl;
        variant = tex.variant === "slim" ? "slim" : "classic";
      }
      if (!data && skinUrl) data = await api.msSkin(skinUrl).catch(() => null);
      const cape = capeUrl ? await api.msSkin(capeUrl).catch(() => null) : null;
      if (!off) setState(data ? { status: "ready", data, variant, cape } : NONE);
    })();
    return () => {
      off = true;
    };
  }, [uuid, kind, skinUrl, capeUrl, nonce]);

  return state;
}
