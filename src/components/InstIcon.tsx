import type { Instance } from "../api";
import { profileIcon } from "./profileIcons";

/** Ikona profilu: własny/paczkowy obraz, a w razie braku – emoji na kolorowym tle. */
export default function InstIcon({ inst, size = 56, radius = 14 }: { inst: Pick<Instance, "iconData" | "icon" | "color">; size?: number; radius?: number }) {
  const c = inst.color || "#e12525";
  return inst.iconData ? (
    <img className="inst-icon" src={inst.iconData} alt="" draggable={false} style={{ width: size, height: size, borderRadius: radius }} />
  ) : (
    <span
      className="inst-icon emoji"
      style={{ width: size, height: size, borderRadius: radius, background: `linear-gradient(135deg, ${c}, color-mix(in srgb, ${c} 40%, #000))`, color: "#fff" }}
    >
      {(() => {
        const Ico = profileIcon(inst.icon);
        return <Ico size={Math.round(size * 0.5)} strokeWidth={1.8} />;
      })()}
    </span>
  );
}
