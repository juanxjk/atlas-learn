import { history, undo } from "@codemirror/commands";
import { EditorSelection, EditorState } from "@codemirror/state";
import { describe, expect, it } from "vitest";
import cases from "../../../../crates/core/tests/video_time_cases.json";
import { formatTime, insertTimeChange, MAX_SECONDS, parseTime, TIME_TOKEN, timestampToken } from "./videoTime";

// The same table is read by crates/core/src/video_notes.rs, so both languages read and write a time the same way.
describe("times, shared with the core", () => {
  it("has enough cases", () => {
    expect(cases.parse.length).toBeGreaterThanOrEqual(30);
    expect(cases.format.length).toBeGreaterThanOrEqual(8);
  });

  for (const c of cases.parse) {
    it(`reads ${JSON.stringify(c.text)} as ${c.seconds}`, () => {
      expect(parseTime(c.text)).toBe(c.seconds);
    });
  }

  for (const c of cases.format) {
    it(`writes ${c.seconds} as ${c.text}`, () => {
      expect(formatTime(c.seconds)).toBe(c.text);
      expect(parseTime(formatTime(c.seconds))).toBe(c.seconds);
    });
  }

  it("is the largest time the core accepts", () => {
    expect(MAX_SECONDS).toBe(359999);
    expect(formatTime(MAX_SECONDS)).toBe("99:59:59");
  });
});

describe("the token written into a note", () => {
  it("is the whole second, in brackets, and an hour reads h:mm:ss", () => {
    expect(timestampToken(0)).toBe("[0:00]");
    expect(timestampToken(59.999)).toBe("[0:59]");
    expect(timestampToken(3599.9)).toBe("[59:59]");
    expect(timestampToken(3600)).toBe("[1:00:00]");
    expect(timestampToken(3723.5)).toBe("[1:02:03]");
    expect(timestampToken(10_000_000)).toBe("[99:59:59]");
  });

  it("is nothing for a time that is not one", () => {
    for (const bad of [NaN, -1, -0.5, Infinity, -Infinity, null, "5" as unknown as number]) expect(timestampToken(bad), String(bad)).toBeNull();
  });

  it("is read back by the rule that finds times in a note", () => {
    for (const s of [0, 59, 60, 3599, 3600, 3723, 359999]) {
      const token = timestampToken(s)!;
      const found = TIME_TOKEN.exec(token);
      expect(found?.[0]).toBe(token);
      expect(parseTime(found![1])).toBe(s);
    }
  });
});

describe("writing the time into the editor", () => {
  const stateOf = (doc: string, anchor: number, head = anchor) => EditorState.create({ doc, selection: EditorSelection.single(anchor, head), extensions: [history()] });

  it("writes after the cursor and leaves the cursor after it", () => {
    const state = stateOf("ab", 1);
    const next = state.update(insertTimeChange(state, 75.9)!).state;
    expect(next.doc.toString()).toBe("a[1:15] b");
    expect(next.selection.main.head).toBe(1 + "[1:15] ".length);
  });

  it("keeps a selection's text and writes after it", () => {
    const state = stateOf("hello world", 0, 5);
    expect(state.update(insertTimeChange(state, 3)!).state.doc.toString()).toBe("hello[0:03]  world");
  });

  it("is one step of the editor's undo", () => {
    let state = stateOf("note", 4);
    state = state.update(insertTimeChange(state, 61)!).state;
    expect(state.doc.toString()).toBe("note[1:01] ");
    let undone = state;
    undo({ state, dispatch: (tr) => (undone = tr.state) });
    expect(undone.doc.toString()).toBe("note");
  });

  it("writes inside a code fence too, as the user asked, and does nothing without a time", () => {
    const doc = "```js\nx\n```";
    const state = stateOf(doc, 8);
    expect(state.update(insertTimeChange(state, 0)!).state.doc.toString()).toBe("```js\nx\n[0:00] ```");
    for (const bad of [NaN, -1, null, Infinity]) expect(insertTimeChange(state, bad)).toBeNull();
  });
});
