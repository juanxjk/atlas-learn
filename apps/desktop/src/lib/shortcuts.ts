// Which key does what. A drill key records a review, so anything doubtful does nothing.

export type Key = Pick<
  KeyboardEvent,
  "key" | "repeat" | "ctrlKey" | "metaKey" | "altKey" | "shiftKey" | "isComposing" | "defaultPrevented"
>;

/** What surrounds the key press. */
export type Surroundings = {
  /** The focus is in a field or a text editor. */
  typing: boolean;
  /** The focus is on something that Space or Enter already operates. */
  control: boolean;
  /** A dialog or a menu is open. */
  overlay: boolean;
};

const FIELDS = 'input, textarea, select, [contenteditable]:not([contenteditable="false"]), .cm-editor';
const CONTROLS = 'button, a[href], summary, [role="button"], [tabindex]:not([tabindex="-1"])';
const OVERLAYS = 'dialog[open], [role="dialog"], [role="alertdialog"], [role="menu"], .menu, .phrase-toolbar';

export function surroundings(target: EventTarget | null, page: Document = document): Surroundings {
  const element = target instanceof Element ? target : null;
  return {
    typing: !!element?.closest(FIELDS),
    control: !!element?.closest(CONTROLS),
    overlay: !!page.querySelector(OVERLAYS),
  };
}

export type DrillState = {
  kind: "card" | "multiple_choice";
  busy: boolean;
  revealed: boolean;
  options: number;
  picked: boolean;
  answered: boolean;
  /** Another item is left in the session, so putting this one at the end does something. */
  canSkip: boolean;
};

export type DrillAction =
  | { do: "reveal" | "again" | "good" | "answer" | "guess" | "next" | "skip" }
  | { do: "pick"; position: number };

export function drillKey(event: Key, state: DrillState, around: Surroundings): DrillAction | null {
  if (event.repeat || event.isComposing || event.defaultPrevented) return null;
  if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return null;
  if (around.typing || around.overlay || state.busy) return null;

  const { key } = event;
  const space = key === " ";
  const enter = key === "Enter";
  if ((space || enter) && around.control) return null;

  // Skipping records nothing, so it works before an answer is given, never after.
  if (state.canSkip && !state.answered && key.toLowerCase() === "s") return { do: "skip" };

  if (state.kind === "card") {
    if (!state.revealed) return space || enter ? { do: "reveal" } : null;
    if (key === "1") return { do: "again" };
    return key === "2" ? { do: "good" } : null;
  }

  if (state.answered) return enter ? { do: "next" } : null;
  if (/^[1-9]$/.test(key) && Number(key) <= state.options) return { do: "pick", position: Number(key) - 1 };
  if (!state.picked) return null;
  if (enter) return { do: "answer" };
  return key.toLowerCase() === "g" ? { do: "guess" } : null;
}

/** Cmd+S on a Mac, Ctrl+S elsewhere. */
export const isSaveChord = (event: Key, mac: boolean) =>
  event.key.toLowerCase() === "s" &&
  (mac ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey) &&
  !event.altKey &&
  !event.shiftKey;

/**
 * Alt+T (Option+T on a Mac) writes the video's time in the note editor. The key is matched by where it is, as macOS
 * types another character for it; with Ctrl (AltGr) or Cmd it is something else.
 */
export const isInsertTimeChord = (event: Key & { code: string }) =>
  event.code === "KeyT" && event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey && !event.repeat && !event.isComposing && !event.defaultPrevented;

/** Save works while typing in the editor's own fields; cancel only outside any field. */
export function editorKey(
  event: Key,
  state: { busy: boolean; mac: boolean },
  around: Surroundings & { inside: boolean },
): "save" | "cancel" | null {
  if (event.repeat || event.isComposing || event.defaultPrevented) return null;
  if (around.overlay || state.busy) return null;
  if (isSaveChord(event, state.mac)) return around.inside || !around.typing ? "save" : null;
  if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return null;
  return event.key === "Escape" && !around.typing ? "cancel" : null;
}
