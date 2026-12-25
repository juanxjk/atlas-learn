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
  /** The only one open is the toolbar or panel of a highlight, which Save works over. */
  highlightOnly?: boolean;
};

const FIELDS = 'input, textarea, select, [contenteditable]:not([contenteditable="false"]), .cm-editor';
const CONTROLS = 'button, a[href], summary, [role="button"], [tabindex]:not([tabindex="-1"])';
const DIALOGS = 'dialog[open], [role="dialog"], [role="alertdialog"], [role="menu"], .menu';
const OVERLAYS = `${DIALOGS}, .phrase-toolbar`;

export function surroundings(target: EventTarget | null, page: Document = document): Surroundings {
  const element = target instanceof Element ? target : null;
  return {
    typing: !!element?.closest(FIELDS),
    control: !!element?.closest(CONTROLS),
    overlay: !!page.querySelector(OVERLAYS),
    highlightOnly: !page.querySelector(DIALOGS),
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

/** Save works while typing in the editor's own fields; cancel only outside any field. */
export function editorKey(
  event: Key,
  state: { busy: boolean; mac: boolean },
  around: Surroundings & { inside: boolean },
): "save" | "cancel" | null {
  if (event.repeat || event.isComposing || event.defaultPrevented) return null;
  const chord = isSaveChord(event, state.mac);
  if (state.busy || (around.overlay && !(chord && around.highlightOnly))) return null;
  if (chord) return around.inside || !around.typing ? "save" : null;
  if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return null;
  return event.key === "Escape" && !around.typing ? "cancel" : null;
}
