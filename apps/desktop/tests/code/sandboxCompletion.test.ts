import { CompletionContext, type CompletionResult } from "@codemirror/autocomplete";
import { EditorState } from "@codemirror/state";
import { describe, expect, it } from "vitest";
import { sandboxCompletion } from "$lib/code/sandboxCompletion";

function labels(language: "lua" | "javascript", doc: string, explicit = false) {
  const state = EditorState.create({ doc });
  const result = sandboxCompletion(language)(
    new CompletionContext(state, doc.length, explicit),
  ) as CompletionResult | null;
  return result ? (result.options as { label: string }[]).map((o) => o.label) : null;
}

describe("sandbox completion", () => {
  it("offers library members after a dot", () => {
    expect(labels("lua", "string.fo")).toContain("format");
    expect(labels("javascript", "Math.fl")).toContain("floor");
  });

  it("never offers what the sandbox removes", () => {
    const lua = labels("lua", "re") ?? [];
    for (const gone of [
      "require",
      "load",
      "loadfile",
      "dofile",
      "collectgarbage",
      "warn",
      "io",
      "os",
      "debug",
      "package",
    ]) {
      expect(lua).not.toContain(gone);
    }
    expect(labels("lua", "string.du")).not.toContain("dump");
  });

  it("does not offer webview globals to JavaScript", () => {
    const js = labels("javascript", "fe", true) ?? [];
    for (const web of ["window", "document", "fetch", "__TAURI__", "localStorage"]) expect(js).not.toContain(web);
    expect(js).toContain("console");
  });

  it("stays quiet on one letter, on unknown objects and on inherited names", () => {
    expect(labels("lua", "s")).toBeNull();
    expect(labels("lua", "thing.fo")).toBeNull();
    expect(labels("javascript", "constructor.na")).toBeNull();
    expect(labels("javascript", "obj.cons")).toBeNull();
    expect(labels("lua", "a.string.fo")).toBeNull();
  });
});
