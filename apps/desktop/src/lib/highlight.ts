// Colors code blocks in rendered content, with the same parsers as the editor.
import { LanguageDescription } from "@codemirror/language";
import { languages } from "@codemirror/language-data";
import { classHighlighter, highlightCode } from "@lezer/highlight";

/** Longer blocks stay plain, to keep the window responsive. */
export const MAX_HIGHLIGHT = 20_000;

async function highlight(block: HTMLElement) {
  const source = block.textContent ?? "";
  const description = LanguageDescription.matchLanguageName(languages, block.dataset.lang ?? "", false);
  if (!description || source.length > MAX_HIGHLIGHT) return;
  const support = await description.load();

  // Built from text nodes only: nothing in the code is ever read as HTML.
  const out = document.createDocumentFragment();
  const put = (text: string, classes: string) => {
    if (!classes) return void out.append(text);
    const span = document.createElement("span");
    span.className = classes;
    span.textContent = text;
    out.append(span);
  };
  highlightCode(source, support.language.parser.parse(source), classHighlighter, put, () => put("\n", ""));
  block.replaceChildren(out);
}

export async function highlightBlocks(root: HTMLElement): Promise<void> {
  const blocks = root.querySelectorAll<HTMLElement>("pre code[data-lang]");
  // A language that fails to load leaves its block plain.
  await Promise.allSettled([...blocks].map(highlight));
}
