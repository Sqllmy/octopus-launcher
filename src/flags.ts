/** Kod języka (plik `locales/`) → kod kraju ISO 3166 do flagi. */
const COUNTRY: Record<string, string> = {
  ar: "SA", bg: "BG", cs: "CZ", da: "DK", de: "DE", el: "GR", en: "GB", es: "ES", fi: "FI", fr: "FR", hr: "HR", hu: "HU",
  id: "ID", it: "IT", ja: "JP", ko: "KR", lt: "LT", nl: "NL", no: "NO", pl: "PL", pt: "PT", ro: "RO", ru: "RU", sk: "SK",
  sr: "RS", sv: "SE", tr: "TR", uk: "UA", vi: "VN", "zh-cn": "CN", "zh-tw": "TW",
};

/** Emoji flagi dla kodu języka albo `null` (język własny bez znanego kraju – UI pokazuje ikonę globu). */
export function flagFor(code: string): string | null {
  const lc = code.toLowerCase();
  let cc = COUNTRY[lc];
  if (!cc) {
    const region = /^[a-z]{2,3}[-_]([a-z]{2})$/.exec(lc)?.[1];
    cc = region ? region.toUpperCase() : "";
  }
  if (!/^[A-Z]{2}$/.test(cc)) return null;
  return String.fromCodePoint(...[...cc].map((c) => 0x1f1e6 + c.charCodeAt(0) - 65));
}
