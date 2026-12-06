// Content may come from an agent that read untrusted pages: treat all of it as hostile.
import DOMPurify from "dompurify";
import katex from "katex";
import { Marked, type TokenizerAndRendererExtension } from "marked";

const escape = (s: string) =>
  s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);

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
    renderer: (token) => katex.renderToString(token.tex, { displayMode: display, throwOnError: false }),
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
    link: ({ text, href }) => `${escape(text)} (${escape(href)})`,
  },
});

export function render(source: string): string {
  const html = marked.parse(source, { async: false });
  return DOMPurify.sanitize(html, { FORBID_TAGS: ["img", "iframe", "a", "form", "style"] });
}
