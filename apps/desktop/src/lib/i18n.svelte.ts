// Interface texts. Study content is never translated: only the app's own words go through `t`.
import { en, type Key } from "./i18n/en";
import { es } from "./i18n/es";
import { ptBR } from "./i18n/pt-BR";

/** The names are written in their own language, so a reader can always find theirs. */
export const LOCALES = [
  { id: "en", name: "English", tag: "en" },
  { id: "pt-BR", name: "Português (Brasil)", tag: "pt-BR" },
  { id: "es", name: "Español", tag: "es" },
] as const;

export type Locale = (typeof LOCALES)[number]["id"];

const dictionaries: Record<Locale, Record<Key, string>> = { en, "pt-BR": ptBR, es };

export const state = $state<{ locale: Locale }>({ locale: "en" });

export const setLocale = (locale: Locale) => void (state.locale = locale);

export type Params = Record<string, string | number>;

/**
 * Looks a key up in `words`, then in `fallback`, then gives the key itself. With a `count`, the plural form
 * of `locale` is used. Parameters are put in as text: the result must be shown as text, never as HTML.
 */
export function render(words: Record<string, string>, fallback: Record<string, string>, locale: string, key: string, params?: Params): string {
  let text: string | undefined;
  if (params && typeof params.count === "number") {
    const form = new Intl.PluralRules(locale).select(params.count);
    text = words[`${key}.${form}`] ?? words[`${key}.other`] ?? fallback[`${key}.${form}`] ?? fallback[`${key}.other`];
  }
  text ??= words[key] ?? fallback[key] ?? key;
  return params ? text.replace(/\{(\w+)\}/g, (hole, name: string) => (name in params ? String(params[name]) : hole)) : text;
}

/** The text for a key in the active language. A missing text falls back to English. */
export const t = (key: Key, params?: Params): string => render(dictionaries[state.locale], en, state.locale, key, params);

/** Dates and numbers follow the language too. */
export const formatDate = (when: Date | number, options?: Intl.DateTimeFormatOptions) =>
  new Intl.DateTimeFormat(state.locale, options).format(when);
export const formatNumber = (value: number) => new Intl.NumberFormat(state.locale).format(value);
