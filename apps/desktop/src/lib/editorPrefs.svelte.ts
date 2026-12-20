// How the code editors look is a choice about this device, like the theme: it stays in the webview's storage.

export const WRAP_KEY = "atlas-learn.codeWrap";

/** A stored value is trusted only if it is one of ours. */
export const parseWrap = (value: unknown): boolean => value === "on";

function read(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function write(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    // Storage can be blocked; the choice then lasts only until the app closes.
  }
}

export const SIZE_KEY = "atlas-learn.codeSize";
export const SIZE_DEFAULT = 14;
export const SIZE_MIN = 10;
export const SIZE_MAX = 28;

/** A stored size is a whole number of pixels; anything else is the default, and a size outside the range is brought into it. */
export function parseSize(value: unknown): number {
  if (typeof value !== "string" || !/^-?\d+(\.\d+)?$/.test(value.trim())) return SIZE_DEFAULT;
  return Math.min(SIZE_MAX, Math.max(SIZE_MIN, Math.round(Number(value))));
}

export const editorPrefs = $state({ wrap: parseWrap(read(WRAP_KEY)), fontSize: parseSize(read(SIZE_KEY)) });

/** Sets the size, kept within range, and remembers it. */
export function setFontSize(px: number) {
  editorPrefs.fontSize = Math.min(SIZE_MAX, Math.max(SIZE_MIN, Math.round(px)));
  write(SIZE_KEY, String(editorPrefs.fontSize));
}

export function setWrap(on: boolean) {
  editorPrefs.wrap = on;
  write(WRAP_KEY, on ? "on" : "off");
}
