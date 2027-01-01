// Which pane the note editor shows is a choice about this device, like the theme: it stays in the webview's storage.

export type NoteView = "edit" | "preview";

export const NOTE_VIEW_KEY = "atlas-learn.noteView";

/** A stored value is trusted only if it is one of ours. */
export const parseNoteView = (value: unknown): NoteView => (value === "preview" ? "preview" : "edit");

export function loadNoteView(): NoteView {
  try {
    return parseNoteView(localStorage.getItem(NOTE_VIEW_KEY));
  } catch {
    return "edit";
  }
}

export function saveNoteView(view: NoteView) {
  try {
    localStorage.setItem(NOTE_VIEW_KEY, view);
  } catch {
    // Storage can be blocked; the choice then lasts only until the editor closes.
  }
}
