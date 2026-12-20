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

export const editorPrefs = $state({ wrap: parseWrap(read(WRAP_KEY)) });

export function setWrap(on: boolean) {
  editorPrefs.wrap = on;
  write(WRAP_KEY, on ? "on" : "off");
}
