// @vitest-environment jsdom
import { completionStatus, currentCompletions, startCompletion } from "@codemirror/autocomplete";
import { openSearchPanel } from "@codemirror/search";
import { Compartment } from "@codemirror/state";
import { EditorView, runScopeHandlers } from "@codemirror/view";
import { afterEach, describe, expect, it, vi } from "vitest";
import { editorPhrases, editorSetup } from "$lib/ui/editorSetup";
import { setLocale } from "$lib/i18n.svelte";
import { surroundings } from "$lib/shortcuts";

// jsdom does not measure text; the editor only needs these to exist.
Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
Range.prototype.getBoundingClientRect = () => new DOMRect();

const views: EditorView[] = [];
afterEach(() => {
  for (const v of views.splice(0)) v.destroy();
  setLocale("en");
});

function open(doc: string, words = true) {
  const parent = document.body.appendChild(document.createElement("div"));
  const view = new EditorView({ parent, doc, extensions: [editorSetup({ words }), editorPhrases()] });
  views.push(view);
  return view;
}

function press(v: EditorView, key: string, shiftKey = false) {
  return runScopeHandlers(
    v,
    new KeyboardEvent("keydown", { key, shiftKey, bubbles: true, cancelable: true }),
    "editor",
  );
}

/** Waits for the suggestions to open, and then past the moment in which CodeMirror ignores a key that takes one. */
async function suggestions(v: EditorView) {
  await vi.waitFor(() => expect(completionStatus(v.state)).toBe("active"), { timeout: 20_000 });
  await new Promise((resolve) => setTimeout(resolve, 100));
}

describe("editor setup", () => {
  it("indents with Tab and dedents with Shift-Tab", () => {
    const v = open("x");
    v.dispatch({ selection: { anchor: 0 } });
    expect(press(v, "Tab")).toBe(true);
    expect(v.state.doc.toString()).toBe("  x");
    expect(press(v, "Tab", true)).toBe(true);
    expect(v.state.doc.toString()).toBe("x");
  });

  it("closes a bracket as it is typed", () => {
    const v = open("");
    const handled = v.state
      .facet(EditorView.inputHandler)
      .some((handler) => handler(v, 0, 0, "(", () => v.state.update({ changes: { from: 0, insert: "(" } })));
    expect(handled).toBe(true);
    expect(v.state.doc.toString()).toBe("()");
  });

  it("keeps Enter for a new line while a suggestion is open, and Tab takes it", async () => {
    const v = open("endpoint\nend");
    v.dispatch({ selection: { anchor: v.state.doc.length } });
    startCompletion(v);
    await suggestions(v);
    expect(currentCompletions(v.state).map((c) => c.label)).toContain("endpoint");
    press(v, "Enter");
    expect(v.state.doc.toString()).toBe("endpoint\nend\n");

    v.dispatch({
      changes: { from: v.state.doc.length, insert: "endp" },
      selection: { anchor: v.state.doc.length + 4 },
    });
    startCompletion(v);
    await suggestions(v);
    expect(currentCompletions(v.state).map((c) => c.label)).toContain("endpoint");
    expect(press(v, "Tab")).toBe(true);
    expect(v.state.doc.toString()).toBe("endpoint\nend\nendpoint");
  });

  it("shows its own words, and a live editor follows a language change", () => {
    const compartment = new Compartment();
    const parent = document.body.appendChild(document.createElement("div"));
    const v = new EditorView({
      parent,
      doc: "",
      extensions: [editorSetup({ words: false }), compartment.of(editorPhrases())],
    });
    views.push(v);
    expect(v.state.phrase("Find")).toBe("Find");
    setLocale("es");
    v.dispatch({ effects: compartment.reconfigure(editorPhrases()) });
    expect(v.state.phrase("Find")).toBe("Buscar");
    setLocale("pt-BR");
    v.dispatch({ effects: compartment.reconfigure(editorPhrases()) });
    expect(v.state.phrase("replace all")).toBe("substituir tudo");
  });

  it("shows a hostile word in the suggestion list as text, never as markup", async () => {
    const hostile = "<img src=x onerror=alert(1)>";
    const v = open(`aa${hostile.replace(/\W/g, "")} x\naa`, true);
    v.dispatch({ selection: { anchor: v.state.doc.length } });
    startCompletion(v);
    await suggestions(v);
    expect(v.dom.ownerDocument.querySelector(".cm-tooltip-autocomplete img, script")).toBeNull();
    const direct = open(hostile);
    expect(direct.dom.querySelector("img, script")).toBeNull();
  });

  it("counts the real search panel as typing, so drill keys stay off", () => {
    const v = open("a");
    openSearchPanel(v);
    const input = v.dom.querySelector(".cm-search input");
    expect(input).not.toBeNull();
    expect(surroundings(input).typing).toBe(true);
  });
});
