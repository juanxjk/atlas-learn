import { CompletionContext } from "@codemirror/autocomplete";
import { markdown } from "@codemirror/lang-markdown";
import { ensureSyntaxTree } from "@codemirror/language";
import { languages } from "@codemirror/language-data";
import { EditorState } from "@codemirror/state";
import { describe, expect, it } from "vitest";
import { fenceCompletion } from "$lib/notes/fenceCompletion";

function at(doc: string) {
  const state = EditorState.create({ doc, extensions: [markdown({ codeLanguages: languages })] });
  ensureSyntaxTree(state, doc.length, 5000);
  return fenceCompletion(new CompletionContext(state, doc.length, true));
}

describe("fence completion", () => {
  it("offers languages after an opening fence", () => {
    const result = at("text\n```ru");
    expect(result?.from).toBe(8);
    expect(result?.options.map((o) => o.label)).toContain("rust");
  });

  it("works with tildes and an indent, and with nothing typed yet", () => {
    expect(at("  ~~~")?.from).toBe(5);
  });

  it("offers nothing on a closing fence", () => {
    expect(at("```rust\nlet a = 1;\n```")).toBeNull();
    expect(at("~~~\ncode\n~~~")).toBeNull();
  });

  it("stays quiet elsewhere", () => {
    expect(at("a ```ru")).toBeNull();
    expect(at("```rust x")).toBeNull();
    expect(at("plain words")).toBeNull();
  });
});
