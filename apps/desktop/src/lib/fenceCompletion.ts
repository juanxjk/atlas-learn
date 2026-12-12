// Suggests the language word after an opening code fence in a note. Only the app's own list of languages is used.
import { syntaxTree } from "@codemirror/language";
import type { CompletionContext, CompletionResult } from "@codemirror/autocomplete";
import { codeLanguages } from "./languages";

const OPENING = /^[ \t]*(?:`{3,}|~{3,})([\w+#.-]*)$/;

export function fenceCompletion(context: CompletionContext): CompletionResult | null {
  const line = context.state.doc.lineAt(context.pos);
  const before = line.text.slice(0, context.pos - line.from);
  const match = OPENING.exec(before);
  if (!match) return null;
  // A closing fence ends a block that is already open: only an opening one names a language.
  const node = syntaxTree(context.state).resolveInner(line.from + (line.text.length - line.text.trimStart().length), 1);
  const block = node.name === "FencedCode" ? node : node.parent?.name === "FencedCode" ? node.parent : null;
  if (block && block.from < line.from) return null;
  return {
    from: context.pos - match[1].length,
    options: codeLanguages.map(({ name, tag }) => ({ label: tag, detail: name, type: "keyword" })),
    validFor: /^[\w+#.-]*$/,
  };
}
