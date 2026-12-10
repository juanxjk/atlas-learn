// The color theme is a choice about this device, not study data: it stays in the webview's storage.
import { getCurrentWindow } from "@tauri-apps/api/window";

/** The names are ours; the colors are in themes.css. `scheme` is what the window itself should look like. */
export const THEMES = [
  { id: "system", name: "System", scheme: null },
  { id: "light", name: "Light", scheme: "light" },
  { id: "dark", name: "Dark", scheme: "dark" },
  { id: "mono", name: "Black and white", scheme: "dark" },
  { id: "developer", name: "Developer", scheme: "light" },
  { id: "colorful", name: "Colorful", scheme: "light" },
] as const;

export type Theme = (typeof THEMES)[number]["id"];

/** Also written in public/theme.js. */
export const KEY = "atlas-learn.theme";

export const parseTheme = (value: unknown): Theme => THEMES.find((theme) => theme.id === value)?.id ?? "system";

/** The theme on screen. */
export const currentTheme = (): Theme => parseTheme(document.documentElement.dataset.theme);

/** Gives the title bar and native menus the same light or dark look as the page. */
export async function matchWindow(theme: Theme): Promise<void> {
  try {
    await getCurrentWindow().setTheme(THEMES.find((one) => one.id === theme)!.scheme);
  } catch {
    // No native window (a plain browser), or one that cannot change: the page has its colors anyway.
  }
}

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
  void matchWindow(theme);
}
