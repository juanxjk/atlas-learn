// Every word the reader sees must come from a dictionary. This reads the components and fails on a text
// written straight into the markup, or in an attribute that is read aloud or shown as a tooltip.
import { parse } from "svelte/compiler";
import { describe, expect, it } from "vitest";

const ATTRIBUTES = new Set(["title", "aria-label", "placeholder", "alt", "label"]);
/** Names and code that are the same in every language. */
const ALLOWED = new Set(["Atlas Learn", "Juan Carlos", "Lua", "JavaScript", "Markdown", "JSON", "B"]);

/** Every component, as text. */
const components = import.meta.glob("../src/**/*.svelte", { query: "?raw", import: "default", eager: true }) as Record<
  string,
  string
>;

/** A text with two letters in a row is a word; punctuation, numbers and single symbols are not. */
const isWords = (text: string) => /\p{L}{2}/u.test(text) && !ALLOWED.has(text.trim());

type Node = { type: string; [key: string]: unknown };

export function literals(source: string): string[] {
  const found: string[] = [];
  const walk = (node: Node | null | undefined, hidden: boolean) => {
    if (!node || typeof node !== "object") return;
    if (node.type === "Text" && !hidden) {
      const data = String(node.data);
      if (isWords(data)) found.push(data.trim());
    }
    if (node.type === "Attribute" && ATTRIBUTES.has(String(node.name)) && Array.isArray(node.value)) {
      for (const part of node.value as Node[]) {
        if (part.type === "Text" && isWords(String(part.data)))
          found.push(`${node.name}="${String(part.data).trim()}"`);
      }
    }
    // The attribute's own text was judged above; its other values (class names, ids) are not for readers.
    if (node.type === "Attribute" || String(node.type).endsWith("Directive")) return;
    // Code samples and the like are not for translating.
    const skip = hidden || (node.type === "RegularElement" && ["code", "pre", "style"].includes(String(node.name)));
    for (const [key, value] of Object.entries(node)) {
      if (key === "type" || key === "metadata") continue;
      if (Array.isArray(value)) for (const child of value) walk(child as Node, skip);
      else if (value && typeof value === "object") walk(value as Node, skip);
    }
  };
  walk(parse(source, { modern: true }).fragment as unknown as Node, false);
  return found;
}

describe("no literal text in components", () => {
  it("finds a text and an attribute that were written in the markup", () => {
    expect(
      literals(
        '<button title="Save it">Hello there</button><i>{t("x")}</i><code>some code</code><p style:width="{n}rem">{t("y")}</p>',
      ),
    ).toEqual(['title="Save it"', "Hello there"]);
    expect(literals("<p>Atlas Learn</p><p>{n} / {m}</p>")).toEqual([]);
  });

  it("has found the components", () => {
    expect(Object.keys(components).length).toBeGreaterThan(20);
  });

  for (const [file, source] of Object.entries(components)) {
    it(file.replace("../src/", ""), () => {
      expect(literals(source)).toEqual([]);
    });
  }
});
