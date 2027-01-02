// What both editors share: Tab indents, brackets close, completions appear, search is at Mod-F.
// CodeMirror's own words (search panel, completion list) are taken from the app's dictionaries.
import {
  acceptCompletion,
  autocompletion,
  closeBrackets,
  closeBracketsKeymap,
  completeAnyWord,
  completionKeymap,
} from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { bracketMatching, indentOnInput } from "@codemirror/language";
import { highlightSelectionMatches, search, searchKeymap } from "@codemirror/search";
import { EditorState, type Extension } from "@codemirror/state";
import { drawSelection, highlightActiveLine, highlightSpecialChars, keymap } from "@codemirror/view";
import { t } from "../i18n.svelte";
import type { Key } from "../i18n/en";

/** CodeMirror's English phrase, and the dictionary key that replaces it. */
const PHRASES: Record<string, Key> = {
  Find: "editor.find",
  next: "editor.next",
  previous: "editor.previous",
  all: "editor.all",
  "match case": "editor.matchCase",
  regexp: "editor.regexp",
  "by word": "editor.byWord",
  replace: "editor.replace",
  Replace: "editor.replaceField",
  "replace all": "editor.replaceAll",
  close: "editor.close",
  "Go to line": "editor.goToLine",
  go: "editor.go",
  "current match": "editor.currentMatch",
  "on line": "editor.onLine",
  "replaced $ matches": "editor.replacedMatches",
  "replaced match on line $": "editor.replacedMatch",
  Completions: "editor.completions",
  "Selection deleted": "editor.selectionDeleted",
  "Control character": "editor.controlChar",
  "folded code": "editor.foldedCode",
  unfold: "editor.unfold",
  to: "editor.to",
};

/** How to leave the editor with the keyboard. CodeMirror binds Tab focus to a different key on a Mac. */
export const leaveHint = () =>
  t("editor.leaveHint", { keys: navigator.platform.startsWith("Mac") ? "Shift-Alt-M" : "Ctrl-M" });

/** The editor's own words in the active language. Put it in a Compartment and reconfigure it when the language changes. */
export function editorPhrases(): Extension {
  return EditorState.phrases.of(Object.fromEntries(Object.entries(PHRASES).map(([english, key]) => [english, t(key)])));
}

// Enter always inserts a new line: after typing `end` it must not take a suggestion. Tab takes the highlighted one.
const completionKeys = [
  { key: "Tab", run: acceptCompletion },
  ...completionKeymap.filter((binding) => binding.key !== "Enter"),
];

/**
 * `words` also suggests words already in the document. It stays off for notes, where it would only suggest prose.
 * Completion reads the document as text and never runs it.
 */
export function editorSetup({ words }: { words: boolean }): Extension {
  return [
    highlightSpecialChars(),
    history(),
    drawSelection(),
    indentOnInput(),
    bracketMatching(),
    closeBrackets(),
    highlightActiveLine(),
    highlightSelectionMatches(),
    search({ top: true }),
    autocompletion({ defaultKeymap: false }),
    words ? EditorState.languageData.of(() => [{ autocomplete: completeAnyWord }]) : [],
    keymap.of([
      ...closeBracketsKeymap,
      ...completionKeys,
      ...searchKeymap,
      ...historyKeymap,
      ...defaultKeymap,
      indentWithTab,
    ]),
  ];
}
