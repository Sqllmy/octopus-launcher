import { useEffect, useRef } from "react";
import { IdleAnimation, RunningAnimation, SkinViewer as Viewer, WalkingAnimation } from "skinview3d";

export type Anim = "walk" | "run" | "idle";

/** Interaktywny model 3D skina (obracanie myszą, auto-obrót, animacje). */
export default function SkinViewer({
  skin,
  model,
  cape,
  anim,
  width = 280,
  height = 380,
}: {
  skin: string | null;
  model: "classic" | "slim";
  cape: string | null;
  anim: Anim;
  width?: number;
  height?: number;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const viewer = useRef<Viewer | null>(null);

  useEffect(() => {
    if (!canvas.current) return;
    const v = new Viewer({ canvas: canvas.current, width, height, zoom: 0.75 });
    v.autoRotate = true;
    v.autoRotateSpeed = 0.6;
    v.controls.enableZoom = false;
    viewer.current = v;
    return () => {
      v.dispose();
      viewer.current = null;
    };
  }, [width, height]);

  useEffect(() => {
    const v = viewer.current;
    if (!v) return;
    if (skin) v.loadSkin(skin, { model: model === "slim" ? "slim" : "default" }).catch(() => {});
    else v.resetSkin();
  }, [skin, model, width, height]);

  useEffect(() => {
    const v = viewer.current;
    if (!v) return;
    if (cape) v.loadCape(cape).catch(() => {});
    else v.resetCape();
  }, [cape, width, height]);

  useEffect(() => {
    const v = viewer.current;
    if (!v) return;
    v.animation = anim === "walk" ? new WalkingAnimation() : anim === "run" ? new RunningAnimation() : new IdleAnimation();
  }, [anim, width, height]);

  return <canvas ref={canvas} className="skin-canvas" style={{ width, height }} />;
}
