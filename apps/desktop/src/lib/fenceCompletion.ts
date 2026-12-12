// Suggests the language word after an opening code fence in a note. Only the app's own list of languages is used.
import type { CompletionContext, CompletionResult } from "@codemirror/autocomplete";
import { codeLanguages } from "./languages";

const OPENING = /^[ \t]*(?:`{3,}|~{3,})([\w+#.-]*)$/;

export function fenceCompletion(context: CompletionContext): CompletionResult | null {
  const line = context.state.doc.lineAt(context.pos);
  const before = line.text.slice(0, context.pos - line.from);
  const match = OPENING.exec(before);
  if (!match) return null;
  return {
    from: context.pos - match[1].length,
    options: codeLanguages.map(({ name, tag }) => ({ label: tag, detail: name, type: "keyword" })),
    validFor: /^[\w+#.-]*$/,
  };
}
