// Suggests the names a script can really use. The list comes from `sandboxGlobals.json`, which a Rust test keeps equal
// to the real sandbox, so removed functions (`load`, `require`, `io`...) are never offered. Nothing is run to build it.
import type { Completion, CompletionContext, CompletionResult, CompletionSource } from "@codemirror/autocomplete";
import data from "./sandboxGlobals.json";

type Table = { globals: { name: string; kind: string }[]; members: Record<string, string[]> };
const tables: Record<"lua" | "javascript", Table> = { lua: data.lua, javascript: data.js };

function typeOf(kind: string, name: string): string {
  if (kind === "function") return /^[A-Z]/.test(name) ? "class" : "function";
  return kind === "object" ? "namespace" : "variable";
}

export function sandboxCompletion(language: "lua" | "javascript"): CompletionSource {
  const { globals, members } = tables[language];
  const names: Completion[] = globals
    .filter((g) => g.name !== "globalThis" && g.name !== "_G")
    .map((g) => ({
      label: g.name,
      type: typeOf(g.kind, g.name),
    }));

  return (context: CompletionContext): CompletionResult | null => {
    const member = context.matchBefore(/[\w$]+\.[\w$]*$/);
    if (member) {
      // `a.string.fo` is a member of something else, not of `string`.
      if (member.from > 0 && context.state.sliceDoc(member.from - 1, member.from) === ".") return null;
      const dot = member.text.indexOf(".");
      const list = Object.hasOwn(members, member.text.slice(0, dot)) ? members[member.text.slice(0, dot)] : undefined;
      if (!list) return null;
      return {
        from: member.from + dot + 1,
        options: list.map((label) => ({ label, type: "property" })),
        validFor: /^[\w$]*$/,
      };
    }
    const word = context.matchBefore(/[\w$]+$/);
    if (!word || (word.to - word.from < 2 && !context.explicit)) return null;
    // After a dot on something unknown (`value.`), offer nothing rather than the globals.
    if (word.from > 0 && context.state.sliceDoc(word.from - 1, word.from) === ".") return null;
    return { from: word.from, options: names, validFor: /^[\w$]*$/ };
  };
}
