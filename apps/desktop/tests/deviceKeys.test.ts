import { describe, expect, it } from "vitest";
import { DEFAULT_COLOR_KEY } from "$lib/highlights/defaultColor.svelte";
import { SIZE_KEY, WRAP_KEY } from "$lib/code/editorPrefs.svelte";
import { KEY as LOCALE_KEY } from "$lib/locale";
import { NOTE_VIEW_KEY } from "$lib/notes/noteView";
import { KEY as PROMPT_KEY } from "$lib/import/promptChoices";
import { KEY as THEME_KEY } from "$lib/theme";
import { collapsedKey } from "$lib/topics/treeCollapsed";
import { PREVIEWS_KEY } from "$lib/video/videoPreviews.svelte";

// These names are on users' devices. Renaming one loses a setting, so it needs a conversion.
describe("device setting keys", () => {
  it("keep their released names", () => {
    expect([
      DEFAULT_COLOR_KEY,
      WRAP_KEY,
      SIZE_KEY,
      LOCALE_KEY,
      NOTE_VIEW_KEY,
      PROMPT_KEY,
      THEME_KEY,
      PREVIEWS_KEY,
      collapsedKey("x"),
    ]).toEqual([
      "atlas-learn.highlightColor",
      "atlas-learn.codeWrap",
      "atlas-learn.codeSize",
      "atlas-learn.locale",
      "atlas-learn.noteView",
      "atlas-learn.import-prompt",
      "atlas-learn.theme",
      "atlas-learn.videoPreviews",
      "atlas-learn.collapsed.x",
    ]);
  });
});
