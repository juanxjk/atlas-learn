// The color theme is a choice about this device, not study data: it stays in the webview's storage.

/** The names are ours; the colors are in themes.css. */
export const THEMES = [
  { id: "system", name: "System" },
  { id: "light", name: "Light" },
  { id: "dark", name: "Dark" },
  { id: "mono", name: "Black and white" },
  { id: "developer", name: "Developer" },
  { id: "colorful", name: "Colorful" },
] as const;

export type Theme = (typeof THEMES)[number]["id"];

/** Also written in public/theme.js. */
export const KEY = "atlas-learn.theme";

export const parseTheme = (value: unknown): Theme => THEMES.find((theme) => theme.id === value)?.id ?? "system";

/** The theme on screen. */
export const currentTheme = (): Theme => parseTheme(document.documentElement.dataset.theme);

/** Shows a theme and remembers it. "system" is stored as nothing. */
export function chooseTheme(theme: Theme): void {
  if (theme === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = theme;
  try {
    if (theme === "system") localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, theme);
  } catch {
    // Storage refused: the choice lasts until the window closes.
  }
}
