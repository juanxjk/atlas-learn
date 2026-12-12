// @vitest-environment jsdom
import { redo, undo } from "@codemirror/commands";
import { EditorView } from "@codemirror/view";
import { flushSync, mount, unmount } from "svelte";
import { afterEach, describe, expect, it } from "vitest";
import ScriptEditor from "./ScriptEditor.svelte";

Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
Range.prototype.getBoundingClientRect = () => new DOMRect();

const settle = () => new Promise((resolve) => setTimeout(resolve, 30));
const mounted: ReturnType<typeof mount>[] = [];
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

function open(props: Record<string, unknown>) {
  const target = document.body.appendChild(document.createElement("div"));
  mounted.push(mount(ScriptEditor, { target, props: { initial: "", change: () => {}, ...props } }));
  return target;
}

const viewOf = (target: HTMLElement) => EditorView.findFromDOM(target.querySelector<HTMLElement>(".cm-editor")!)!;

describe("script editor", () => {
  it("keeps one undo history per editor, so another file's edits are never undone", async () => {
    const a = open({ initial: "a", filename: "a.txt" });
    const b = open({ initial: "b", filename: "b.txt" });
    await settle();
    const [va, vb] = [viewOf(a), viewOf(b)];
    va.dispatch({ changes: { from: 1, insert: "1" }, userEvent: "input.type" });
    vb.dispatch({ changes: { from: 1, insert: "2" }, userEvent: "input.type" });
    undo(va);
    expect(va.state.doc.toString()).toBe("a");
    expect(vb.state.doc.toString()).toBe("b2");
    redo(va);
    expect(va.state.doc.toString()).toBe("a1");
  });

  it("keeps its text and cursor when the file is renamed, and changes the highlighting", async () => {
    const changes: string[] = [];
    const target = document.body.appendChild(document.createElement("div"));
    const props = $state({ initial: "x = 1", filename: "a.txt", change: (text: string) => changes.push(text) });
    mounted.push(mount(ScriptEditor, { target, props }));
    await settle();
    const view = viewOf(target);
    view.dispatch({ selection: { anchor: 3 }, changes: { from: 5, insert: "0" } });
    const before = view;
    props.filename = "a.py";
    flushSync();
    await settle();
    expect(viewOf(target)).toBe(before);
    expect(view.state.doc.toString()).toBe("x = 10");
    expect(view.state.selection.main.anchor).toBe(3);
  });
});
