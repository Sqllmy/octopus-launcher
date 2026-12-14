import { useRef, useState } from "react";
import { Image, X } from "lucide-react";
import { useTranslation } from "../i18n";
import { PROFILE_ICONS, normalizeIconKey } from "./profileIcons";
import { fileToIconDataUrl } from "../util";


/** Wybór ikony: wbudowane symbole albo własny plik PNG/JPG/WebP. */
export default function IconPicker({
  icon,
  hasImage,
  onEmoji,
  onFile,
  onClearImage,
}: {
  icon: string;
  hasImage: boolean;
  onEmoji: (e: string) => void;
  onFile: (dataUrl: string) => void;
  onClearImage: () => void;
}) {
  const { t } = useTranslation();
  const ref = useRef<HTMLInputElement>(null);
  const [err, setErr] = useState<string | null>(null);
  return (
    <div className="icon-picker">
      <div className="swatches">
        {Object.entries(PROFILE_ICONS).map(([i, Ico]) => (
          <button key={i} className={`icon-pick ${!hasImage && normalizeIconKey(icon) === i ? "on" : ""}`} onClick={() => { onClearImage(); onEmoji(i); }}>
            <Ico size={18} />
          </button>
        ))}
      </div>
      <div className="btn-row">
        <button className="ghost sm" onClick={() => ref.current?.click()}>
          <Image size={15} className="ic" />{t("icon.upload")}
        </button>
        {hasImage && (
          <button className="ghost sm" onClick={onClearImage}>
            <X size={14} className="ic" />{t("icon.remove")}
          </button>
        )}
        <input
          ref={ref}
          type="file"
          accept="image/png,image/jpeg,image/webp"
          hidden
          onChange={async (e) => {
            const f = e.target.files?.[0];
            e.target.value = "";
            if (!f) return;
            try {
              setErr(null);
              onFile(await fileToIconDataUrl(f));
            } catch (x) {
              setErr(String(x));
            }
          }}
        />
      </div>
      {err && <small className="bad-text">{err}</small>}
    </div>
  );
}
