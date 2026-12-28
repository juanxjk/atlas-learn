// The color every new highlight starts in is a choice about this device, like the theme: it stays in the
// webview's storage and is the same for every note. It is shared, so all notes on the page agree.
import { HIGHLIGHT_COLORS, type HighlightColor } from "./api";

export const DEFAULT_COLOR_KEY = "atlas-learn.highlightColor";

/** A stored value is trusted only if it is one of the palette's colors. */
export const parseDefaultColor = (value: unknown): HighlightColor =>
  (HIGHLIGHT_COLORS as readonly unknown[]).includes(value) ? (value as HighlightColor) : "";

function load(): HighlightColor {
  try {
    return parseDefaultColor(localStorage.getItem(DEFAULT_COLOR_KEY));
  } catch {
    return "";
  }
}

/**
 * `value` is the color, or the empty text for none. `marker` is whether the marker is on: while it is, every
 * text selected is highlighted at once. `eraser` is the same for taking highlights off (the two are never on
 * together). Neither is kept: both are off whenever the app opens.
 */
export const defaultColor = $state<{ value: HighlightColor; marker: boolean; eraser: boolean }>({
  value: load(),
  marker: false,
  eraser: false,
});

export function setDefaultColor(color: HighlightColor) {
  defaultColor.value = color;
  try {
    if (color) localStorage.setItem(DEFAULT_COLOR_KEY, color);
    else localStorage.removeItem(DEFAULT_COLOR_KEY);
  } catch {
    // Storage can be blocked; the choice then lasts only until the app closes.
  }
}
