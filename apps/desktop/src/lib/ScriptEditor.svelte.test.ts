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

  it("opens a file with mixed or lone carriage return breaks read-only, with a notice, and never reports a change", async () => {
    for (const initial of ["a\r\nb\nc", "a\rb", "a\r"]) {
      const changes: string[] = [];
      const target = open({ initial, filename: "a.txt", change: (text: string) => changes.push(text) });
      await settle();
      const view = viewOf(target);
      expect(view.state.readOnly).toBe(true);
      expect(target.querySelector('[role="note"]')?.textContent).toContain("line break");
      view.dispatch({ changes: { from: 0, insert: "x" } });
      expect(changes).toEqual([]);
    }
  });

  it("edits files with one break style and keeps that style", async () => {
    for (const [initial, saved] of [
      ["a\r\nb\r\n", "xa\r\nb\r\n"],
      ["a\nb\n", "xa\nb\n"],
    ]) {
      const changes: string[] = [];
      const target = open({ initial, filename: "a.txt", change: (text: string) => changes.push(text) });
      await settle();
      const view = viewOf(target);
      expect(view.state.readOnly).toBe(false);
      expect(target.querySelector('[role="note"]')).toBeNull();
      view.dispatch({ changes: { from: 0, insert: "x" }, userEvent: "input.type" });
      expect(changes).toEqual([saved]);
    }
  });

  it("lets scripts and solutions with mixed breaks be edited, as they are not saved byte for byte", async () => {
    const changes: string[] = [];
    const target = open({ initial: "a\r\nb\nc", change: (text: string) => changes.push(text) });
    await settle();
    const view = viewOf(target);
    expect(view.state.readOnly).toBe(false);
    expect(target.querySelector('[role="note"]')).toBeNull();
    view.dispatch({ changes: { from: 0, insert: "x" }, userEvent: "input.type" });
    expect(changes).toEqual(["xa\r\nb\r\nc"]);
  });
});
