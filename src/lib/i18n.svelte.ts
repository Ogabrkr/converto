// Idioma da interface. A chave de cada texto é o próprio texto em português:
// t("Abrir") → "Open" em inglês. As traduções ficam em locales.ts.
// `npm run check` roda scripts/check-i18n.mjs, que acusa texto sem tradução.
import { ROWS } from "./locales";

export type Lang = "pt" | "en" | "es" | "fr" | "de";

/** Idiomas oferecidos, cada um escrito no próprio idioma. */
export const LANGS: { id: Lang; name: string; tag: string }[] = [
  { id: "pt", name: "Português (Brasil)", tag: "pt-BR" }, // i18n-ignore
  { id: "en", name: "English", tag: "en-US" }, // i18n-ignore
  { id: "es", name: "Español", tag: "es-ES" }, // i18n-ignore
  { id: "fr", name: "Français", tag: "fr-FR" }, // i18n-ignore
  { id: "de", name: "Deutsch", tag: "de-DE" }, // i18n-ignore
];

const COL: Record<Lang, number> = { pt: 0, en: 1, es: 2, fr: 3, de: 4 };
const DICT = new Map<string, string[]>(ROWS.map((r) => [r[0], r]));

class I18n {
  lang = $state<Lang>("pt");
}
export const i18n = new I18n();

function isLang(x: string): x is Lang {
  return x in COL;
}

/** Idioma do sistema (o WebView segue o idioma do Windows); inglês se não for suportado. */
export function systemLang(): Lang {
  for (const l of navigator.languages ?? [navigator.language]) {
    const code = l.slice(0, 2).toLowerCase();
    if (isLang(code)) return code;
  }
  return "en";
}

/** Aplica a configuração ("auto" segue o Windows). */
export function setLang(setting: string | null | undefined) {
  const lang = setting && setting !== "auto" && isLang(setting) ? setting : systemLang();
  i18n.lang = lang;
  document.documentElement.lang = langTag();
}

/** Etiqueta BCP 47 do idioma atual, para datas e números. */
export function langTag(): string {
  return LANGS.find((l) => l.id === i18n.lang)!.tag;
}

/** Traduz um texto e troca {nome} pelos valores dados. */
export function t(pt: string, vars?: Record<string, string | number>): string {
  const lang = i18n.lang;
  let s = lang === "pt" ? pt : DICT.get(pt)?.[COL[lang]] || pt;
  if (vars) s = s.replace(/\{(\w+)\}/g, (m, k) => (k in vars ? String(vars[k]) : m));
  return s;
}

/** Número no formato do idioma (vírgula ou ponto decimal). */
export function num(n: number, digits = 1): string {
  return n.toLocaleString(langTag(), { maximumFractionDigits: digits });
}

/** Separador decimal do idioma ("," ou "."). */
export function decimalSep(): string {
  return (1.5).toLocaleString(langTag()).charAt(1);
}
