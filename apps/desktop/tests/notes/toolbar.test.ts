import { describe, expect, it } from "vitest";
import { type Format, codeBlock, format } from "$lib/notes/toolbar";

function apply(kind: Format, doc: string, from = 0, to = doc.length) {
  const c = format(kind, doc, from, to);
  const result = doc.slice(0, c.from) + c.insert + doc.slice(c.to);
  return { result, selected: result.slice(c.anchor, c.head) };
}

describe("toolbar", () => {
  it("wraps the selection and keeps it selected", () => {
    expect(apply("bold", "a word b", 2, 6)).toEqual({ result: "a **word** b", selected: "word" });
    expect(apply("italic", "word").result).toBe("*word*");
    expect(apply("formula", "x^2").result).toBe("$x^2$");
    expect(apply("code", "x").result).toBe("`x`");
  });

  it("keeps spaces and line breaks outside the marks", () => {
    expect(apply("bold", "word\n").result).toBe("**word**\n");
    expect(apply("italic", " a ").result).toBe(" *a* ");
  });

  it("prefixes whole lines", () => {
    expect(apply("heading", "title", 2, 2).result).toBe("## title");
    expect(apply("list", "intro\none\ntwo\nend", 7, 11).result).toBe("intro\n- one\n- two\nend");
    expect(apply("list", "", 0, 0).result).toBe("- ");
    expect(apply("heading", "\nsecond", 0, 0).result).toBe("## \nsecond");
  });

  it("labels a block with its language", () => {
    expect(codeBlock("x = 1", 0, 5, "python").insert).toBe("```python\nx = 1\n```");
  });

  it("makes fenced blocks on their own lines", () => {
    expect(apply("code", "a\nb").result).toBe("```\na\nb\n```");
    expect(apply("code", "xy", 1, 1).result).toBe("x\n```\n\n```\ny");
  });
});
