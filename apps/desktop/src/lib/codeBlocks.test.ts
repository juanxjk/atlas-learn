// @vitest-environment jsdom
// The code blocks of a note, found the way the note view draws them: what a block's tools run or open must be the code
// shown above them, nothing more and nothing else.
import { describe, expect, it } from "vitest";
import { blockLanguage, codeBlocks, pairCodeBlocks, render } from "./markdown";

const dom = (source: string) => {
  const box = document.createElement("div");
  box.innerHTML = render(source);
  return box;
};
/** The blocks, checked against what the renderer drew: every one lines up with its `pre > code`. */
function blocks(source: string) {
  const found = codeBlocks(source);
  expect(pairCodeBlocks(dom(source), found).length, source).toBe(found.length);
  return found;
}
const fenced = (source: string) => blocks(source).filter((b) => b.fenced);

describe("code blocks of a note", () => {
  it("keeps the text exactly, minus the one line break the renderer adds", () => {
    // Blank lines first and last stay, as Marked keeps them.
    expect(fenced("```lua\n\nprint(1)\n\n```")[0].text).toBe("\nprint(1)\n\n");
    expect(fenced("```\n```")[0].text).toBe("");
    expect(fenced("```\n   \n```")[0].text).toBe("   ");
    expect(fenced("```js\n  indented()\n\ttabbed()\n```")[0].text).toBe("  indented()\n\ttabbed()");
  });

  it("runs only the plan's language words", () => {
    for (const [info, run] of [
      ["Lua", "lua"],
      [" lua ", "lua"],
      ['js title="x"', "javascript"],
      ["javascript", "javascript"],
      ["mjs", "javascript"],
      ["cjs", "javascript"],
    ] as const) {
      expect(fenced(`\`\`\`${info}\nx\n\`\`\``)[0].run, info).toBe(run);
    }
    for (const info of ["{.lua}", "lua5.4", "luau", "ts", "jsx", "node", "text", ""]) {
      expect(fenced(`\`\`\`${info}\nx\n\`\`\``)[0].run, info).toBeNull();
    }
    expect(fenced("```Lua title=x\nx\n```")[0].lang).toBe("lua");
    expect(blockLanguage("LUA")).toBeNull();
  });

  it("reads tilde, long, unclosed and odd fences as Marked does, one block each", () => {
    expect(fenced("~~~lua\nprint(1)\n~~~").map((b) => [b.run, b.text])).toEqual([["lua", "print(1)"]]);
    expect(fenced("````\n```lua\nx\n```\n````").map((b) => b.text)).toEqual(["```lua\nx\n```"]);
    // Unclosed: it takes the rest of the note, and the runner, not the app, finds it wrong.
    expect(fenced("```lua\nprint(1)\nmore text").map((b) => b.text)).toEqual(["print(1)\nmore text"]);
    // A backtick in the info word is no fence: only the closing line opens one, with nothing in it.
    expect(fenced("```lua`x\nprint\n```").map((b) => [b.run, b.text])).toEqual([[null, ""]]);
  });

  it("gives indented code no tools, and a fence in a list or a quote its text without the indent or `> `", () => {
    const found = blocks("para\n\n    indented code\n\n```lua\nx\n```");
    expect(found.map((b) => [b.index, b.fenced])).toEqual([
      [0, false],
      [1, true],
    ]);
    expect(fenced("- item\n\n  ```lua\n  print(1)\n    deeper\n  ```\n")[0].text).toBe("print(1)\n  deeper");
    expect(fenced("> ```js\n> console.log(1)\n> ```\n")[0].text).toBe("console.log(1)");
    expect(fenced("1. step\n\n    ~~~lua\n    print(2)\n    ~~~\n")[0].text).toBe("print(2)");
  });

  it("gives line feeds for CRLF and lone CR, and the placeholder characters of highlights as the view shows them", () => {
    expect(fenced("```lua\r\na\r\nb\rc\r\n```")[0].text).toBe("a\nb\nc");
    expect(fenced("```\n\uE000x\uE0011\uE002\n```")[0].text).toBe("\uFFFDx\uFFFD1\uFFFD");
  });

  it("keeps a highlight marker in code as literal text, in any fence", () => {
    for (const source of [
      "```\n==a=={id=abcd1234}\n```",
      "~~~lua\n==a=={id=abcd1234}\n~~~",
      "> ~~~\n> ==a=={id=abcd1234}\n> ~~~",
      "- ~~~\n  ==a=={id=abcd1234}\n  ~~~",
      "1. step\n\n    ~~~\n    ==a=={id=abcd1234}\n    ~~~",
    ]) {
      expect(fenced(`==b== first\n\n${source}`)[0].text, source).toBe("==a=={id=abcd1234}");
      expect(dom(source).querySelector("mark"), source).toBeNull();
    }
  });

  it("finds 2,000 blocks in order, quickly", () => {
    const source = Array.from({ length: 2000 }, (_, i) => `\`\`\`lua\nprint(${i})\n\`\`\``).join("\n\n");
    const start = performance.now();
    const found = codeBlocks(source);
    const paired = pairCodeBlocks(dom(source), found);
    expect(performance.now() - start).toBeLessThan(3000);
    expect(paired.length).toBe(2000);
    expect(paired.every(({ block, code }, i) => block.index === i && code.textContent === `print(${i})\n`)).toBe(true);
  });

  it("attaches nothing when the drawn code does not line up with the blocks", () => {
    const found = codeBlocks("```lua\nprint(1)\n```");
    // The render fell back to the plain text.
    const fallback = document.createElement("div");
    fallback.innerHTML = `<pre>${"```lua\nprint(1)\n```"}</pre>`;
    expect(pairCodeBlocks(fallback, found)).toEqual([]);
    // As many blocks, but other text.
    expect(pairCodeBlocks(dom("```lua\nprint(2)\n```"), found)).toEqual([]);
    // One more block.
    expect(pairCodeBlocks(dom("```lua\nprint(1)\n```\n\n```\nx\n```"), found)).toEqual([]);
  });

  it("never draws the fence word as markup, and does not run a hostile one", () => {
    for (const info of ['"><img src=x onerror=alert(1)>', "a".repeat(5000), "lua\u202Eexe"]) {
      const source = `\`\`\`${info}\nx\n\`\`\``;
      expect(dom(source).querySelector("img, [onerror], [src]"), info).toBeNull();
      const [block] = fenced(source);
      expect(block.run, info).toBeNull();
      expect(block.text).toBe("x");
    }
  });

  it("finds nothing in a note without code and never throws", () => {
    expect(codeBlocks("just text, `inline code` and $x$")).toEqual([]);
    expect(codeBlocks("")).toEqual([]);
    expect(() => codeBlocks("[".repeat(10_000) + "```".repeat(3000))).not.toThrow();
  });
});
