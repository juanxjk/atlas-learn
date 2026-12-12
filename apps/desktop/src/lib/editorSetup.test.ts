// @vitest-environment jsdom
import { EditorView, runScopeHandlers } from "@codemirror/view";
import { afterEach, describe, expect, it } from "vitest";
import { editorPhrases, editorSetup } from "./editorSetup";
import { setLocale } from "./i18n.svelte";
import { surroundings } from "./shortcuts";

let view: EditorView | undefined;
afterEach(() => view?.destroy());

function open(doc: string, words = true) {
  const parent = document.body.appendChild(document.createElement("div"));
  view = new EditorView({ parent, doc, extensions: [editorSetup({ words }), editorPhrases()] });
  return view;
}

function press(v: EditorView, key: string, shiftKey = false) {
  return runScopeHandlers(v, new KeyboardEvent("keydown", { key, shiftKey, bubbles: true, cancelable: true }), "editor");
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

  it("keeps Enter for a new line", () => {
    const v = open("end");
    v.dispatch({ selection: { anchor: 3 } });
    press(v, "Enter");
    expect(v.state.doc.toString()).toBe("end\n");
  });

  it("shows its own words in the active language", () => {
    setLocale("es");
    const v = open("");
    expect(v.state.phrase("Find")).toBe("Buscar");
    setLocale("pt-BR");
    expect(open("").state.phrase("Find")).toBe("Buscar");
    expect(open("").state.phrase("replace all")).toBe("substituir tudo");
    setLocale("en");
    expect(open("").state.phrase("Find")).toBe("Find");
  });

  it("keeps a hostile word as text in the document, never as markup", () => {
    const v = open('<img src=x onerror="alert(1)"> <script>x</script>');
    expect(v.dom.querySelector("img, script")).toBeNull();
  });

  it("counts the search panel as typing, so drill keys stay off", () => {
    const v = open("a");
    const input = v.dom.appendChild(document.createElement("input"));
    expect(surroundings(input).typing).toBe(true);
  });
});
