// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { loadNoteView, NOTE_VIEW_KEY, parseNoteView, saveNoteView } from "$lib/notes/noteView";

describe("note view", () => {
  beforeEach(() => localStorage.clear());

  it("opens on the editor by default", () => {
    expect(loadNoteView()).toBe("edit");
  });

  it("remembers the last choice", () => {
    saveNoteView("preview");
    expect(loadNoteView()).toBe("preview");
    saveNoteView("edit");
    expect(loadNoteView()).toBe("edit");
  });

  it("ignores a stored value that is not ours", () => {
    localStorage.setItem(NOTE_VIEW_KEY, "<b>x</b>");
    expect(loadNoteView()).toBe("edit");
    expect(parseNoteView(null)).toBe("edit");
  });
});
