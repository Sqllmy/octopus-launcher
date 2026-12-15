import { useEffect, useState } from "react";
import { Copy, Minus, Square, X } from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import logo from "../assets/Octopus_logo.png";
import { useTranslation } from "../i18n";

/**
 * Własny pasek tytułu (okno ma `decorations: false`). Przeciąganie obsługuje
 * `data-tauri-drag-region` na kontenerze; przyciski są poza strefą przeciągania.
 */
export default function TitleBar() {
  const { t } = useTranslation();
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    const win = getCurrentWindow();
    const sync = () => win.isMaximized().then(setMaximized).catch(() => {});
    sync();
    const un = win.onResized(sync);
    return () => {
      un.then((f) => f());
    };
  }, []);

  const win = () => getCurrentWindow();

  return (
    <header className="titlebar" data-tauri-drag-region>
      <div className="tb-brand" data-tauri-drag-region>
        <img src={logo} alt="" draggable={false} />
        <span>Octopus Launcher</span>
      </div>
      <div id="titlebar-status" className="tb-status" />
      <div className="tb-controls">
        <button className="tb-btn" onClick={() => win().minimize()} title={t("window.minimize")} aria-label={t("window.minimize")}>
          <Minus size={15} />
        </button>
        <button
          className="tb-btn"
          onClick={() => win().toggleMaximize()}
          title={maximized ? t("window.restore") : t("window.maximize")}
          aria-label={maximized ? t("window.restore") : t("window.maximize")}
        >
          {maximized ? (
            <Copy size={13} />
          ) : (
            <Square size={13} />
          )}
        </button>
        <button className="tb-btn close" onClick={() => win().close()} title={t("window.close")} aria-label={t("window.close")}>
          <X size={16} />
        </button>
      </div>
    </header>
  );
}
