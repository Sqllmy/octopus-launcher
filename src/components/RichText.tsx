import { useMemo } from "react";
import DOMPurify from "dompurify";
import { marked } from "marked";
import { openUrl } from "../api";

marked.setOptions({ gfm: true, breaks: false });

let hooked = false;
function ensureHooks() {
  if (hooked) return;
  hooked = true;
  DOMPurify.addHook("afterSanitizeAttributes", (node) => {
    if (node.tagName === "A") {
      node.removeAttribute("target");
      node.setAttribute("rel", "noopener noreferrer");
    }
    if (node.tagName === "IMG") {
      node.setAttribute("loading", "lazy");
      node.removeAttribute("width");
      node.removeAttribute("height");
      const src = node.getAttribute("src") ?? "";
      if (src.startsWith("http://")) node.setAttribute("src", "https://" + src.slice(7));
    }
  });
}

export function renderRich(text: string, format: "markdown" | "html"): string {
  ensureHooks();
  const html = format === "markdown" ? (marked.parse(text, { async: false }) as string) : text;
  return DOMPurify.sanitize(html, {
    FORBID_TAGS: ["style", "iframe", "form", "input", "button", "textarea", "select", "object", "embed", "link", "meta"],
    FORBID_ATTR: ["style", "srcset"],
    ALLOWED_URI_REGEXP: /^(?:https?:|mailto:|#|\/(?!\/)|\.{0,2}\/|[^:]*$)/i,
    ALLOW_DATA_ATTR: false,
    USE_PROFILES: { html: true },
  });
}

/** Bezpiecznie renderuje Markdown lub HTML z API (Modrinth / CurseForge / FTB) w stylu ciemnego UI. */
export default function RichText({ text, format }: { text: string; format: "markdown" | "html" }) {
  const html = useMemo(() => renderRich(text, format), [text, format]);
  return (
    <div
      className="rich"
      dangerouslySetInnerHTML={{ __html: html }}
      onClick={(e) => {
        const a = (e.target as HTMLElement).closest("a");
        if (!a) return;
        e.preventDefault();
        let href = a.getAttribute("href") ?? "";
        if (href.startsWith("//")) href = "https:" + href;
        if (href.startsWith("http://")) href = "https://" + href.slice(7);
        if (href.startsWith("https://")) openUrl(href).catch(() => {});
      }}
    />
  );
}
