// Content may come from an agent that read untrusted pages: treat all of it as hostile.
import DOMPurify from "dompurify";
import katex from "katex";
import { Marked, type TokenizerAndRendererExtension } from "marked";

const escape = (s: string) =>
  s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);

/** Longer formulas are shown as their source. */
export const MAX_FORMULA = 2000;

// A formula that defines its own macros can expand into minutes of work or run out of memory.
const MACROS = /\\(?:[egx]?def|let|futurelet|newcommand|renewcommand|providecommand|global)(?![a-zA-Z])/;

function formula(tex: string, display: boolean): string {
  const source = () => `<code>${escape(tex.slice(0, MAX_FORMULA))}</code>`;
  if (tex.length > MAX_FORMULA || MACROS.test(tex)) return source();
  try {
    return katex.renderToString(tex, { displayMode: display, throwOnError: false, maxExpand: 200, maxSize: 50 });
  } catch {
    // Deep nesting overflows the stack, which `throwOnError` does not cover.
    return source();
  }
}

function math(name: string, level: "block" | "inline", rule: RegExp, display: boolean): TokenizerAndRendererExtension {
  return {
    name,
    level,
    // Where this could begin. A display formula only starts its own line, or it would cut paragraphs apart.
    start: (src) => (display ? /\n\$\$/ : /\$/).exec(src)?.index,
    tokenizer(src) {
      const match = rule.exec(src);
      if (match) return { type: name, raw: match[0], tex: match[1] };
    },
    renderer: (token) => formula(token.tex, display),
  };
}

const marked = new Marked({
  extensions: [
    math("blockMath", "block", /^\$\$([\s\S]+?)\$\$(?:\n|$)/, true),
    math("inlineMath", "inline", /^\$((?:\\.|[^$\\\n])+?)\$/, false),
  ],
  renderer: {
    // Raw HTML is shown as text, images and links are not followed.
    html: ({ text }) => escape(text),
    code: ({ text, lang }) =>
      `<pre><code data-lang="${escape(lang?.trim().split(/\s+/)[0] ?? "")}">${escape(text)}\n</code></pre>`,
    image: ({ text }) => escape(text),
    // The address sits in its own span so that counting and marking learned phrases can skip it.
    link: ({ text, href }) => `${escape(text)} <span class="md-href">(${escape(href)})</span>`,
  },
});

export function render(source: string): string {
  try {
    const html = marked.parse(source, { async: false });
    return DOMPurify.sanitize(html, { FORBID_TAGS: ["img", "iframe", "a", "form", "style"] });
  } catch {
    // Extreme nesting: show the text rather than leave the screen broken.
    return `<pre>${escape(source)}</pre>`;
  }
}
