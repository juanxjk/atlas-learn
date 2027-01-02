// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { render } from "$lib/markdown/markdown";
import {
  changeMarker,
  colorMarkers,
  countOccurrences,
  erase,
  paint,
  paintAll,
  paintEvery,
  removeMarker,
  removeMarkers,
  splitMarker,
} from "$lib/highlights/highlightEdits";
import { MAX_MARKERS, parseMarkers } from "$lib/markdown/highlightSyntax";

const at = (body: string, text: string, nth = 0) => {
  let i = -1;
  for (let k = 0; k <= nth; k++) i = body.indexOf(text, i + 1);
  return [i, i + text.length] as [number, number];
};
const ok = (e: ReturnType<typeof paint>) => {
  if (!e.ok) throw new Error("refused: " + e.reason);
  return e.body;
};

describe("painting a highlight", () => {
  it("wraps the selected text, in a color", () => {
    const body = "A cup of tea please.";
    expect(ok(paint(body, ...at(body, "cup of tea")))).toBe("A ==cup of tea== please.");
    expect(ok(paint(body, ...at(body, "cup of tea"), "blue"))).toBe("A ==cup of tea=={blue} please.");
  });

  it("takes in the punctuation that touches the selection, but not a mark inside a word", () => {
    const body = 'He said: "A cup of tea, please?" It costs 3.5 e.g. now.';
    expect(ok(paint(body, ...at(body, "tea")))).toBe('He said: "A cup of ==tea,== please?" It costs 3.5 e.g. now.');
    expect(ok(paint(body, ...at(body, "please")))).toBe('He said: "A cup of tea, ==please?"== It costs 3.5 e.g. now.');
    expect(ok(paint(body, ...at(body, "A cup")))).toBe('He said: =="A cup== of tea, please?" It costs 3.5 e.g. now.');
    expect(ok(paint(body, ...at(body, "3")))).toBe('He said: "A cup of tea, please?" It costs ==3==.5 e.g. now.');
    expect(ok(paint("see (tea)!", 5, 8))).toBe("see ==(tea)!==");
    expect(ok(paint("¿qué tal?", 1, 4))).toBe("==¿qué== tal?");
  });

  it("trims spaces and takes the right copy of a repeated word", () => {
    const body = "tea and tea and tea";
    expect(ok(paint(body, 7, 12))).toBe("tea and ==tea== and tea");
    expect(ok(paint(body, ...at(body, "tea", 2)))).toBe("tea and tea and ==tea==");
  });

  it("keeps formatting inside and splits at lines, list items, table cells and code", () => {
    expect(ok(paint("**Anna:** A cup", 0, 15))).toBe("==**Anna:** A cup==");
    expect(ok(paint("- one\n- two\n- three", 2, 19))).toBe("- ==one==\n- ==two==\n- ==three==");
    expect(ok(paint("para one\n\npara two", 0, 18))).toBe("==para one==\n\n==para two==");
    expect(ok(paint("| a | b |\n|---|---|\n| c | d |", 0, 30))).toBe("| ==a== | ==b== |\n|---|---|\n| ==c== | ==d== |");
    expect(ok(paint("see `code` here", 0, 15))).toBe("==see== `code` ==here==");
    expect(ok(paint("# Title\n\n> quoted", 0, 18))).toBe("# ==Title==\n\n> ==quoted==");
  });

  it("keeps the markers balanced with bold and italic", () => {
    // Starting inside the bold text but ending outside it: the whole bold text is taken in.
    expect(ok(paint("**Anna:** A cup", 2, 15))).toBe("==**Anna:** A cup==");
    // Ending inside the bold text while starting outside it.
    expect(ok(paint("A cup **of tea**", 2, 14))).toBe("A ==cup **of tea**==");
    // Both ends inside the same bold text: stays inside.
    expect(ok(paint("**one two three**", 2, 9))).toBe("**==one two==  three**".replace("==  three", "== three"));
    expect(ok(paint("*a* and ~~b~~", 1, 12))).toBe("==*a* and ~~b~~==");
  });

  it("does not take square brackets in, so a highlight in link text stays possible", () => {
    const body = "see [tea](http://x) now";
    expect(ok(paint(body, ...at(body, "tea")))).toBe("see [==tea==](http://x) now");
  });

  it("never writes into indented code and skips rows that hold no text", () => {
    const code = "Intro.\n\n    let a = 1;\n\nOutro.";
    expect(ok(paint(code, 0, code.length))).toBe("==Intro.==\n\n    let a = 1;\n\n==Outro.==");
    // Indented text under a list item is not code.
    expect(ok(paint("- item\n\n    more of it", 2, 22))).toBe("- ==item==\n\n    ==more of it==");
    expect(ok(paint("Title\n-----\nText\n\n***\n\nEnd", 0, 28))).toBe("==Title==\n-----\n==Text==\n\n***\n\n==End==");
    expect(ok(paint("a | b\n--|--\nc | d", 0, 17))).toContain("==a");
  });

  it("is refused when there is nothing to highlight", () => {
    expect(paint("   ", 0, 3)).toEqual({ ok: false, reason: "none" });
    expect(paint("`code`", 0, 6)).toEqual({ ok: false, reason: "none" });
    expect(paint("```\nx\n```", 0, 9)).toEqual({ ok: false, reason: "none" });
  });

  it("paints over an existing highlight like a marker pen", () => {
    const body = "==one two three==";
    // Over the middle: the old one keeps both sides.
    expect(ok(paint(body, ...at(body, "two"), "pink"))).toBe("==one== ==two=={pink} ==three==");
    // Over a whole one: replaced.
    expect(ok(paint("a ==b== c", 4, 5, "green"))).toBe("a ==b=={green} c");
  });

  it("joins touching highlights of the same look, and refuses different ones that touch", () => {
    expect(ok(paint("==ab==(cd)", 6, 10))).toBe("==ab(cd)==");
    expect(paint("==ab==(cd)", 6, 10, "blue")).toEqual({ ok: false, reason: "touching" });
  });

  it("round-trips: what is written reads back", () => {
    let body = "The quick brown fox jumps over the lazy dog.";
    body = ok(paint(body, ...at(body, "quick brown"), "yellow"));
    body = ok(paint(body, ...at(body, "lazy dog"), "pink"));
    expect(parseMarkers(body).map((m) => [body.slice(m.textFrom, m.textTo), m.color])).toEqual([
      ["quick brown", "yellow"],
      ["lazy dog.", "pink"],
    ]);
  });

  it("refuses to go over the limit", () => {
    const body = Array.from({ length: MAX_MARKERS }, (_, i) => `==w${i}==`).join(" ") + " extra";
    expect(paint(body, body.length - 5, body.length)).toEqual({ ok: false, reason: "limit" });
  });

  it("paints several ranges at once", () => {
    const body = "one two three";
    expect(ok(paintAll(body, [at(body, "one"), at(body, "three")], "blue"))).toBe("==one=={blue} two ==three=={blue}");
  });

  it("works around highlights already in the text when positions are in the source", () => {
    const body = "==one== two three";
    expect(ok(paint(body, ...at(body, "three")))).toBe("==one== two ==three==");
    expect(ok(paint(body, ...at(body, "two")))).toBe("==one== ==two== three");
  });
});

describe("erasing and changing highlights", () => {
  it("takes part of a highlight off and keeps what is left, with its look", () => {
    const body = "==one two three=={blue}";
    expect(ok(erase(body, ...at(body, "two")))).toBe("==one=={blue} two ==three=={blue}");
    expect(ok(erase(body, ...at(body, "one two three")))).toBe("one two three");
    expect(erase("plain", 0, 5)).toEqual({ ok: false, reason: "none" });
  });

  it("removes, recolors and keys the note of a highlight by number", () => {
    const body = "==a== and ==b=={blue} and ==c==";
    expect(ok(removeMarker(body, 1))).toBe("==a== and b and ==c==");
    expect(ok(removeMarkers(body, [0, 2]))).toBe("a and ==b=={blue} and c");
    expect(ok(changeMarker(body, 0, { color: "pink", id: "abcd1234" }))).toBe(
      "==a=={pink id=abcd1234} and ==b=={blue} and ==c==",
    );
    expect(ok(changeMarker("==a=={id=abcd1234}", 0, { id: "" }))).toBe("==a==");
    expect(ok(changeMarker(body, 1, { color: "" }))).toBe("==a== and ==b== and ==c==");
    expect(ok(colorMarkers(body, [0, 2], "green"))).toBe("==a=={green} and ==b=={blue} and ==c=={green}");
    expect(removeMarker(body, 9)).toEqual({ ok: false, reason: "none" });
  });

  it("gives the second piece of a cut highlight a new id, and says which note to copy", () => {
    const body = "==one two three=={blue id=abcd1234}";
    const edit = erase(body, ...at(body, "two"));
    if (!edit.ok) throw new Error(edit.reason);
    const markers = parseMarkers(edit.body);
    expect(markers.map((m) => [edit.body.slice(m.textFrom, m.textTo), m.color])).toEqual([
      ["one", "blue"],
      ["three", "blue"],
    ]);
    expect(markers[0].id).toBe("abcd1234");
    expect(markers[1].id).not.toBe("abcd1234");
    expect(markers[1].id).toMatch(/^[a-z0-9]{8}$/);
    expect(edit.copies).toEqual([{ from: "abcd1234", to: markers[1].id }]);
  });

  it("splits a highlight into one per word, the note staying with the first", () => {
    const body = "A ==cup of tea=={blue id=abcd1234} please";
    const edit = splitMarker(body, 0);
    expect(ok(edit)).toBe("A ==cup=={blue id=abcd1234} ==of=={blue} ==tea=={blue} please");
    expect(splitMarker("==one==", 0)).toEqual({ ok: false, reason: "none" });
    expect(ok(splitMarker("==well-known words==", 0))).toBe("==well-known== ==words==");
    // Chinese, Japanese and Korean have no spaces to split at: one word, nothing to split.
    expect(splitMarker("私は==学校に行く==", 0)).toEqual({ ok: false, reason: "none" });
  });
});

describe("every occurrence", () => {
  it("counts and highlights whole words, outside code and formulas, ignoring case", () => {
    const body = "Tea, tea and teas.\n\n`tea` and $tea$ and (tea)";
    expect(countOccurrences(body, "tea")).toBe(3);
    expect(ok(paintEvery(body, "tea", "green"))).toBe(
      "==Tea,=={green} ==tea=={green} and teas.\n\n`tea` and $tea$ and ==(tea)=={green}",
    );
  });

  it("finds words next to combining marks and in notes with a dotted capital I", () => {
    expect(countOccurrences("İstanbul tea and tea", "tea")).toBe(2);
    expect(countOccurrences("caf\u0065\u0301 and cafe", "cafe")).toBe(1);
  });

  it("skips what is already highlighted the same and handles CJK without spaces", () => {
    expect(ok(paintEvery("==tea== and tea", "tea"))).toBe("==tea== and ==tea==");
    expect(ok(paintEvery("私は学校に行く。学校へ", "学校"))).toBe("私は==学校==に行く。==学校==へ");
  });
});

describe("setIds and paintWords", () => {
  it("sets and takes off ids of several highlights in one text", async () => {
    const { setIds } = await import("$lib/highlights/highlightEdits");
    const edit = setIds(
      "==a=={blue} ==b=={id=bbbb} ==c==",
      new Map([
        [0, "aaaa"],
        [1, ""],
      ]),
    );
    expect(edit).toMatchObject({ ok: true, body: "==a=={blue id=aaaa} ==b== ==c==" });
    expect(setIds("no highlights", new Map([[0, "aaaa"]]))).toEqual({ ok: false, reason: "none" });
  });

  it("paints each word apart, with new ids, and refuses a range that touches a highlight or has one word", async () => {
    const { paintWords } = await import("$lib/highlights/highlightEdits");
    let n = 0;
    const next = () => `id${String(++n).padStart(4, "0")}`;
    const text = "Say **well-known** words, please.";
    const from = text.indexOf("**well");
    const to = text.indexOf(", please");
    expect(paintWords(text, from, to, "", next)).toMatchObject({
      ok: true,
      body: "Say **==well-known=={id=id0001}** ==words=={id=id0002}, please.",
    });
    expect(paintWords("one ==two== three", 0, 17, "", next)).toEqual({ ok: false, reason: "none" });
    expect(paintWords("one two", 0, 3, "", next)).toEqual({ ok: false, reason: "none" });
    expect(paintWords("one two", 0, 7, "green", next)).toMatchObject({
      ok: true,
      body: "==one=={green id=id0004} ==two=={green id=id0005}",
    });
  });
});

describe("paint: formatting around code", () => {
  const painted = (body: string, from = 0) => {
    const edit = paint(body, from, body.length);
    return edit.ok ? edit.body : edit.reason;
  };
  it("leaves out a mark that only closes or opens the formatting around code", () => {
    expect(painted("- **`npm`** runs it", 4)).toBe("- **`npm`** ==runs it==");
    expect(painted("**`npm`** runs it", 2)).toBe("**`npm`** ==runs it==");
    expect(painted("Use **`npm`**")).toBe("==Use== **`npm`**");
    expect(painted("`x`**bold**")).toBe("`x`==**bold**==");
    expect(painted("*a*`x`")).toBe("==*a*==`x`");
  });

  it("never changes the rendered text where punctuation touches formatted code", () => {
    const text = (body: string) => {
      const box = document.createElement("div");
      box.innerHTML = render(body);
      return box.textContent;
    };
    for (const body of [
      "Use **`npm`**, then go on",
      "Read (**`npm`** docs) first",
      "The *`x`*-axis is here",
      "Use **`npm`**, then go\n\nthree four",
    ]) {
      expect(text(painted(body)), body).toBe(text(body));
    }
  });
});
