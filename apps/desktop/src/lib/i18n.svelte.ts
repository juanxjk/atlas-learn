// Interface texts. Study content is never translated: only the app's own words go through `t`.
import { en, type Key } from "./i18n/en";
import { es } from "./i18n/es";
import { ptBR } from "./i18n/pt-BR";

import { detectLocale, rememberLocale, storedLocale, type Locale } from "./locale";

export { LOCALES, type Locale } from "./locale";

const dictionaries: Record<Locale, Record<Key, string>> = { en, "pt-BR": ptBR, es };

/** `choice` is null while the interface follows the system. */
export const state = $state<{ locale: Locale; choice: Locale | null }>({ locale: "en", choice: null });

export function setLocale(locale: Locale) {
  state.locale = locale;
  if (typeof document !== "undefined") document.documentElement.lang = locale;
}

/** Picks the stored choice or the system language. Run once, before the app is drawn. */
export function initLocale() {
  state.choice = storedLocale();
  setLocale(state.choice ?? detectLocale(navigator.languages ?? [navigator.language]));
}

/** Shows a language and remembers it. `null` follows the system again. */
export function chooseLocale(choice: Locale | null) {
  state.choice = choice;
  rememberLocale(choice);
  setLocale(choice ?? detectLocale(navigator.languages ?? [navigator.language]));
}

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
