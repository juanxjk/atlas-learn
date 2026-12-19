// Which topics are folded in the sidebar is a choice about this device and profile, like the theme: it stays in
// the webview's storage and is never study data.

export const collapsedKey = (profile: string) => `atlas-learn.collapsed.${profile}`;

/** A stored value is trusted only if it is a list of whole numbers. */
export function parseCollapsed(value: unknown): number[] {
  if (typeof value !== "string") return [];
  try {
    const list: unknown = JSON.parse(value);
    return Array.isArray(list) ? list.filter((id): id is number => Number.isSafeInteger(id)) : [];
  } catch {
    return [];
  }
}

export function loadCollapsed(profile: string): number[] {
  try {
    return parseCollapsed(localStorage.getItem(collapsedKey(profile)));
  } catch {
    return [];
  }
}

export function saveCollapsed(profile: string, ids: number[]) {
  try {
    if (ids.length) localStorage.setItem(collapsedKey(profile), JSON.stringify(ids));
    else localStorage.removeItem(collapsedKey(profile));
  } catch {
    // Storage can be blocked; the folds then last only until the app closes.
  }
}
