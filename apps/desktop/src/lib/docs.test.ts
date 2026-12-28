import { describe, expect, it } from "vitest";
import { anchors, brokenLinks, privateWords, slug } from "./docsCheck";

const raw = import.meta.glob("../../../../docs/*.md", { query: "?raw", import: "default", eager: true }) as Record<
  string,
  string
>;
const files = Object.fromEntries(Object.entries(raw).map(([path, text]) => [path.split("/").pop() as string, text]));

describe("the check itself", () => {
  const sample = {
    "a.md": "# One\n\n## Two words\n\n[ok](b.md) [ok](#two-words) [bad](b.md#nope) [gone](c.md)\n\n`[code](c.md)`\n",
    "b.md": "# B\n",
  };
  it("finds a missing file and a missing heading, and skips code", () => {
    expect(brokenLinks("a.md", sample)).toEqual(["a.md: b.md#nope (no such heading)", "a.md: c.md (no such file)"]);
  });
  it("numbers repeated headings like GitHub", () => {
    expect([...anchors("# A\n\n# A\n")]).toEqual(["a", "a-1"]);
    expect(slug("Adding, choosing and removing")).toBe("adding-choosing-and-removing");
  });
  it("finds private words and places", () => {
    for (const bad of [
      "see plans-x",
      "the documentation branch",
      "/Users/me/x",
      "on feat/help",
      "mail me@x.org",
      "C:\\Users\\me",
    ]) {
      expect(privateWords("x.md", bad), bad).not.toEqual([]);
    }
    expect(privateWords("x.md", "plain words, a/b and branches in general")).toEqual([]);
  });
});

describe("docs/", () => {
  it("has files", () => expect(Object.keys(files).length).toBeGreaterThan(10));
  it("lists every file in the index once", () => {
    const index = files["README.md"];
    for (const name of Object.keys(files)) {
      if (name !== "README.md") expect(index.split(`](${name})`).length - 1, name).toBe(1);
    }
  });
  for (const name of Object.keys(files)) {
    it(`${name} has no broken link or anchor`, () => expect(brokenLinks(name, files)).toEqual([]));
    it(`${name} has nothing private`, () => expect(privateWords(name, files[name])).toEqual([]));
  }
});
