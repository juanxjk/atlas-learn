// Names, titles and keys on the check panel come from a pasted reply. Characters that draw nothing or turn
// the text around are written out, so two names that differ never look alike, and long text is cut.
// Variation selectors 15 and 16 are left as they are: emoji use them.
const HIDDEN = /[\p{Cc}\p{Cf}\p{Zl}\p{Zp}\p{Default_Ignorable_Code_Point}]/gu;
export const MAX_SHOWN = 80;

export function shownText(text: string, max = MAX_SHOWN): string {
  const chars = [...text];
  const cut = chars.length > max ? `${chars.slice(0, max).join("")}…` : text;
  return cut.replace(HIDDEN, (hidden) =>
    hidden === "\uFE0E" || hidden === "\uFE0F"
      ? hidden
      : `⟨U+${hidden.codePointAt(0)!.toString(16).toUpperCase().padStart(4, "0")}⟩`,
  );
}
