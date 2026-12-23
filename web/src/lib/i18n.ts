// The public pages' language. English text is the key, so a page reads as it looks, and `t` accepts
// only text that has its Indonesian. Like the clock in time.ts the choice is one for the whole
// page: the public layout sets it, and the team's pages set it back to English.
import { ID } from "@/lib/i18n.id";

export type Lang = "en" | "id";
export type Text = keyof typeof ID;

let lang: Lang = "en";

export function setLang(next: Lang): void {
  lang = next;
}

export function isIndonesian(): boolean {
  return lang === "id";
}

/** The text in the page's language, with each `{name}` filled in. */
export function t(text: Text, values: Record<string, string | number> = {}): string {
  return (lang === "id" ? ID[text] : text).replace(/\{(\w+)\}/g, (whole, name: string) => String(values[name] ?? whole));
}

/** A sentence the server wrote, such as why it refused a field. One that has no Indonesian stays
 * in English. */
export function said(message: string): string {
  return Object.hasOwn(ID, message) ? t(message as Text) : message;
}

/** `99.87%`, and `99,87%` in Indonesian. */
export function percent(n: number): string {
  const s = `${n.toFixed(2)}%`;
  return lang === "id" ? s.replace(".", ",") : s;
}

const PARAM = "lang";

/** The language a URL asks for with `?lang=`. */
export function langOf(params: URLSearchParams): Lang | null {
  const asked = params.get(PARAM);
  return asked === "id" || asked === "en" ? asked : null;
}

/** The same query with the language set. */
export function withLang(params: URLSearchParams, next: Lang): URLSearchParams {
  const out = new URLSearchParams(params);
  out.set(PARAM, next);
  return out;
}
