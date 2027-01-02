// The topic a new name stands for in the instructions for an AI agent.
import type { TopicPath } from "./tree";

/** The same as `MAX_DEPTH` in `crates/core/src/content/format.rs`. */
export const MAX_DEPTH = 16;

/** Names that the core holds to be the same: without case, whichever way their accents are written. */
const same = (a: string, b: string) => a.normalize("NFC").toLowerCase() === b.normalize("NFC").toLowerCase();

/**
 * The path of `name` inside `parent` (empty for the top level). A sibling that already has the name is
 * used as it is spelled. Null with no name yet; "deep" when the parent is as deep as a path can be.
 */
export function newTopic(topics: TopicPath[], parent: string[], name: string): string[] | "deep" | null {
  const wanted = name.trim();
  if (!wanted) return null;
  if (parent.length >= MAX_DEPTH) return "deep";
  const sibling = topics.find(
    (one) =>
      one.names.length === parent.length + 1 &&
      parent.every((above, i) => one.names[i] === above) &&
      same(one.names[parent.length], wanted),
  );
  return sibling ? sibling.names : [...parent, wanted];
}

/** For the filter of the picker: "calculo" finds "Cálculo". */
export const searchable = (text: string) => text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
