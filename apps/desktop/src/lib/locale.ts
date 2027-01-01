// The language is a choice about this device, like the theme: it stays in the webview's storage, never in study data.

/** The names are written in their own language, so a reader can always find theirs. */
export const LOCALES = [
  { id: "en", name: "English" },
  { id: "pt-BR", name: "Português (Brasil)" },
  { id: "es", name: "Español" },
] as const;

export type Locale = (typeof LOCALES)[number]["id"];

export const KEY = "atlas-learn.locale";

/** A stored value is trusted only if it is one of ours. */
export const parseLocale = (value: unknown): Locale | null => LOCALES.find((one) => one.id === value)?.id ?? null;

/** The first of the system's languages we speak (any Portuguese is pt-BR, any Spanish is es), else English. */
export function detectLocale(languages: readonly string[]): Locale {
  for (const tag of languages) {
    const base = tag.toLowerCase().split("-")[0];
    if (base === "en") return "en";
    if (base === "pt") return "pt-BR";
    if (base === "es") return "es";
  }
  return "en";
}

/** What the user chose, or null for "follow the system". */
export function storedLocale(): Locale | null {
  try {
    return parseLocale(localStorage.getItem(KEY));
  } catch {
    return null;
  }
}

export function rememberLocale(choice: Locale | null): void {
  try {
    if (choice) localStorage.setItem(KEY, choice);
    else localStorage.removeItem(KEY);
  } catch {
    // Storage refused: the choice lasts until the window closes.
  }
}
