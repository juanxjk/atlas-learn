// Checks on help articles, used by the tests. An article is plain Markdown with no HTML and no links.

/** The text without code fences and code spans, where `<` and URLs are just characters. */
export function withoutCode(source: string): string {
  return source
    .replace(/^( {0,3})(`{3,}|~{3,})[^\n]*\n[\s\S]*?(?:^\1\2[`~]*[ \t]*$|(?![\s\S]))/gm, "")
    .replace(/`[^`\n]*`/g, "");
}

/** An HTML tag or comment outside code. A lone `<` such as in "a < b" is not one. */
export const hasHtml = (source: string): boolean => /<\/?[A-Za-z][^>\n]*>|<!--/.test(withoutCode(source));

/** Any link: `[x](y)`, `[x][ref]`, `[ref]: url`, `<https://...>` or a bare address. */
export const hasLink = (source: string): boolean => {
  const text = withoutCode(source);
  return /\]\(|\]\[|^\s{0,3}\[[^\]]+\]:|<[A-Za-z][A-Za-z0-9+.-]*:[^>\s]*>|\b(?:https?|ftp|file|javascript|data):|\bwww\./im.test(
    text,
  );
};

export type Shape = { headings: number; items: number; codeSpans: number; bold: number };

/** What a translation must keep: how many headings, list items, code spans and bold labels. */
export function shape(source: string): Shape {
  const prose = source.replace(/^( {0,3})(`{3,}|~{3,})[^\n]*\n[\s\S]*?(?:^\1\2[`~]*[ \t]*$|(?![\s\S]))/gm, "");
  const text = withoutCode(source);
  return {
    headings: (text.match(/^#{1,6}\s/gm) ?? []).length,
    items: (text.match(/^\s*(?:[-*+]|\d+\.)\s/gm) ?? []).length,
    codeSpans: (prose.match(/`[^`\n]*`/g) ?? []).length,
    bold: boldLabels(source).length,
  };
}

/** Bold text is reserved for names shown in the interface, so each must equal a dictionary value. */
export const boldLabels = (source: string): string[] =>
  [...withoutCode(source).matchAll(/\*\*([^*\n]+)\*\*/g)].map((m) => m[1].trim());
