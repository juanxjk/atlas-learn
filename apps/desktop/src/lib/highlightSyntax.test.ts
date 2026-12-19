import { describe, expect, it } from "vitest";
import { MAX_NOTE, formatAttributes, parseMarkers, stripNotes } from "./highlightSyntax";

const texts = (body: string) => parseMarkers(body).map((m) => body.slice(m.textFrom, m.textTo));

describe("finding highlights in a note", () => {
  it("finds plain, colored and noted markers", () => {
    const body = '==one== and ==two=={blue} and ==three=={blue note="a hot drink"} and ==four=={note="n"}';
    const found = parseMarkers(body);
    expect(found.map((m) => [body.slice(m.textFrom, m.textTo), m.color, m.note])).toEqual([
      ["one", "", ""],
      ["two", "blue", ""],
      ["three", "blue", "a hot drink"],
      ["four", "", "n"],
    ]);
    // The positions cover exactly the marker with its attribute block.
    expect(body.slice(found[2].from, found[2].to)).toBe('==three=={blue note="a hot drink"}');
  });

  it("allows formatting inside and a note with quotes and backslashes", () => {
    const body = '==**Anna:** A cup of tea, please.=={orange note="she said \\"two\\" \\\\ ok"}';
    const [m] = parseMarkers(body);
    expect(body.slice(m.textFrom, m.textTo)).toBe("**Anna:** A cup of tea, please.");
    expect(m.note).toBe('she said "two" \\ ok');
    expect(m.color).toBe("orange");
  });

  it("does not take equals signs that are not highlights", () => {
    for (const body of ["x == y", "a==b and c==d", "1 === 2", "==== line", "==  spaced==", "==a ==", "\\==a==", "== a==", "a ==b== c==d", "====a===="]) {
      // `a ==b== c==d` is the one real marker among these.
      const expected = body === "a ==b== c==d" ? ["b"] : [];
      expect(texts(body), body).toEqual(expected);
    }
  });

  it("is not a highlight across a line break, in code or in a formula", () => {
    expect(texts("==one\ntwo==")).toEqual([]);
    expect(texts("`==a==` and ==b==")).toEqual(["b"]);
    expect(texts("```\n==a==\n```\n==b==")).toEqual(["b"]);
    expect(texts("~~~js\n==a==\n~~~\n==b==")).toEqual(["b"]);
    expect(texts("$a==b$ and ==c==")).toEqual(["c"]);
    expect(texts("==a `code` b==")).toEqual([]);
    expect(texts("==a $x$ b==")).toEqual([]);
  });

  it("treats a broken attribute block as plain text after a valid marker", () => {
    for (const rest of ["{bluee}", "{blue blue}", '{note="x}', '{note="a\\n"}', "{blue", '{note="a" note="b"}', "{ }x"]) {
      const body = `==a==${rest}`;
      const [m] = parseMarkers(body);
      expect(m, rest).toBeDefined();
      if (rest !== "{ }x") {
        expect(m.attrFrom, rest).toBe(m.attrTo);
        expect(m.to, rest).toBe(5);
      }
    }
    expect(parseMarkers("==a=={ }")[0].attrTo).toBe(8);
  });

  it("refuses a note over the limit and accepts one at it", () => {
    const at = "a".repeat(MAX_NOTE);
    expect(parseMarkers(`==x=={note="${at}"}`)[0].note).toBe(at);
    expect(parseMarkers(`==x=={note="${at}a"}`)[0].note).toBe("");
  });

  it("finds many markers in order and ignores an unmatched opener", () => {
    expect(texts("==a== ==b== ==c")).toEqual(["a", "b"]);
    expect(texts("==a== text ==b==\n\n- ==c==")).toEqual(["a", "b", "c"]);
  });

  it("handles other scripts and accents", () => {
    expect(texts("私は==学校==に行く")).toEqual(["学校"]);
    expect(texts("¿==qué tal==?")).toEqual(["qué tal"]);
  });

  it("is quick on a long note", () => {
    const body = "word ==marked== text. ".repeat(50_000);
    const start = Date.now();
    expect(parseMarkers(body).length).toBe(50_000);
    expect(Date.now() - start).toBeLessThan(2000);
  });
});

describe("writing attributes and copying without notes", () => {
  it("writes the block, escaping quotes and backslashes and folding whitespace", () => {
    expect(formatAttributes("", "")).toBe("");
    expect(formatAttributes("blue", "")).toBe("{blue}");
    expect(formatAttributes("", " a\n b ")).toBe('{note="a b"}');
    expect(formatAttributes("pink", 'say "hi" \\')).toBe('{pink note="say \\"hi\\" \\\\"}');
    // What is written is read back the same.
    const body = `==x==${formatAttributes("pink", 'say "hi" \\')}`;
    expect(parseMarkers(body)[0].note).toBe('say "hi" \\');
  });

  it("keeps a pipe in a note safe for a table cell", () => {
    expect(formatAttributes("", "a|b")).toBe('{note="a\\|b"}');
    expect(parseMarkers(`| ==x=={note="a\\|b"} | y |`)[0].note).toBe("a|b");
  });

  it("does not read equals signs in link addresses or autolinks", () => {
    expect(texts("==see [l](http://x/?a==b) here==")).toEqual([]);
    expect(texts("[l](http://x/?a==b) and ==ok==")).toEqual(["ok"]);
    expect(texts("<https://x.com/a==b> ==ok== http://y.com/c==d")).toEqual(["ok"]);
  });

  it("takes every note out and keeps text, markers and colors", () => {
    const body = '# T\n\n==a=={blue note="n1"} and ==b=={note="n \\"2\\""} and ==c=={pink} and ==d==\n\n```\n==e=={note="in code"}\n```\n';
    expect(stripNotes(body)).toBe('# T\n\n==a=={blue} and ==b== and ==c=={pink} and ==d==\n\n```\n==e=={note="in code"}\n```\n');
  });

  it("returns a note without highlights unchanged", () => {
    expect(stripNotes("plain **text**")).toBe("plain **text**");
  });
});
