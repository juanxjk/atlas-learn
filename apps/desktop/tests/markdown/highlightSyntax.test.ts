import { describe, expect, it } from "vitest";
import {
  HIGHLIGHT_ID,
  formatAttributes,
  namedIds,
  newHighlightId,
  parseMarkers,
  stripIds,
} from "$lib/markdown/highlightSyntax";

const texts = (body: string) => parseMarkers(body).map((m) => body.slice(m.textFrom, m.textTo));

describe("finding highlights in a note", () => {
  it("finds plain, colored and noted (by id) markers", () => {
    const body = "==one== and ==two=={blue} and ==three=={blue id=abcd1234} and ==four=={id=wxyz9999} and =={pink}x==";
    const found = parseMarkers(body);
    expect(found.map((m) => [body.slice(m.textFrom, m.textTo), m.color, m.id])).toEqual([
      ["one", "", ""],
      ["two", "blue", ""],
      ["three", "blue", "abcd1234"],
      ["four", "", "wxyz9999"],
      ["{pink}x", "", ""],
    ]);
    // The positions cover exactly the marker with its attribute block.
    expect(body.slice(found[2].from, found[2].to)).toBe("==three=={blue id=abcd1234}");
  });

  it("takes the color and the id in either order, once each", () => {
    expect(parseMarkers("==a=={id=abcd blue}")[0]).toMatchObject({ color: "blue", id: "abcd" });
    for (const rest of [
      "{blue blue}",
      "{id=abcd id=efgh}",
      "{id=abc}",
      "{id=ABCD}",
      "{id=}",
      `{id=${"a".repeat(17)}}`,
      '{note="x"}',
      "{bluee}",
      "{blue",
      "{id=ab_cd}",
    ]) {
      const [m] = parseMarkers(`==a==${rest}`);
      expect(m, rest).toBeDefined();
      // A broken block is plain text after a valid marker.
      expect(m.attrFrom, rest).toBe(m.attrTo);
      expect(m.id, rest).toBe("");
    }
    expect(parseMarkers(`==a=={id=${"a".repeat(16)}}`)[0].id).toBe("a".repeat(16));
  });

  it("allows formatting inside", () => {
    const body = "==**Anna:** A cup of tea, please.=={orange id=note0001}";
    const [m] = parseMarkers(body);
    expect(body.slice(m.textFrom, m.textTo)).toBe("**Anna:** A cup of tea, please.");
    expect(m.color).toBe("orange");
  });

  it("does not take equals signs that are not highlights", () => {
    for (const body of [
      "x == y",
      "a==b and c==d",
      "1 === 2",
      "==== line",
      "==  spaced==",
      "==a ==",
      "\\==a==",
      "== a==",
      "a ==b== c==d",
      "====a====",
    ]) {
      const expected = body === "a ==b== c==d" ? ["b"] : [];
      expect(texts(body), body).toEqual(expected);
    }
  });

  it("is not a highlight across a line break, in code or in a formula, though it may hold one", () => {
    expect(texts("==one\ntwo==")).toEqual([]);
    expect(texts("`==a==` and ==b==")).toEqual(["b"]);
    expect(texts("```\n==a==\n```\n==b==")).toEqual(["b"]);
    expect(texts("~~~js\n==a==\n~~~\n==b==")).toEqual(["b"]);
    expect(texts("$a==b$ and ==c==")).toEqual(["c"]);
    expect(texts("==a `code` b==")).toEqual([]);
    expect(texts("==a $x$ b==")).toEqual(["a $x$ b"]);
  });

  it("does not read equals signs in link addresses or autolinks", () => {
    expect(texts("==see [l](http://x/?a==b) here==")).toEqual([]);
    expect(texts("[l](http://x/?a==b) and ==ok==")).toEqual(["ok"]);
    expect(texts("<https://x.com/a==b> ==ok== http://y.com/c==d")).toEqual(["ok"]);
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

describe("writing attributes, ids and copying", () => {
  it("writes the block", () => {
    expect(formatAttributes("", "")).toBe("");
    expect(formatAttributes("blue", "")).toBe("{blue}");
    expect(formatAttributes("", "abcd1234")).toBe("{id=abcd1234}");
    expect(formatAttributes("pink", "abcd1234")).toBe("{pink id=abcd1234}");
    expect(parseMarkers(`==x==${formatAttributes("pink", "abcd1234")}`)[0]).toMatchObject({
      color: "pink",
      id: "abcd1234",
    });
  });

  it("makes ids that read back and are not taken", () => {
    const taken = new Set<string>();
    for (let i = 0; i < 200; i++) {
      const id = newHighlightId(taken);
      expect(HIGHLIGHT_ID.test(id)).toBe(true);
      expect(taken.has(id)).toBe(false);
      taken.add(id);
    }
  });

  it("takes every id out and keeps text, markers and colors", () => {
    const body =
      "# T\n\n==a=={blue id=abcd1234} and ==b=={id=wxyz9999} and ==c=={pink} and ==d==\n\n```\n==e=={id=incode01}\n```\n";
    expect(stripIds(body)).toBe(
      "# T\n\n==a=={blue} and ==b== and ==c=={pink} and ==d==\n\n```\n==e=={id=incode01}\n```\n",
    );
  });

  it("returns a note without ids unchanged", () => {
    expect(stripIds("plain **text** ==a==")).toBe("plain **text** ==a==");
  });
});

describe("the ids a text holds", () => {
  it("names them as the core does", () => {
    expect([...namedIds("id=id=abcd \u24d0id=efgh {id=ijkl} grid=mnop")].sort()).toEqual(["abcd", "efgh", "ijkl"]);
  });
});
