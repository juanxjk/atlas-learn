import type { Anchor } from "../ui/menuPosition";
import { loadCollapsed, saveCollapsed } from "./treeCollapsed";

// Which sidebar row is being renamed, getting a subtopic or showing a menu, and which topics are folded.
export const treeUi = $state({
  input: null as { id: number; kind: "rename" | "add" } | null,
  /** The topic whose menu is open, where, and the button it came from, if any. */
  context: null as { id: number; anchor: Anchor; opener?: HTMLElement } | null,
  /** The topic being moved by its arrows. */
  moving: null as number | null,
  profile: "",
  collapsed: [] as number[],
});

export function closeTreeUi() {
  treeUi.input = null;
  treeUi.context = null;
}

/** Reads the folds saved for a profile. */
export function useCollapsed(profile: string) {
  treeUi.profile = profile;
  treeUi.collapsed = loadCollapsed(profile);
}

export function isCollapsed(id: number) {
  return treeUi.collapsed.includes(id);
}

export function setCollapsed(id: number, collapsed: boolean) {
  if (isCollapsed(id) === collapsed) return;
  treeUi.collapsed = collapsed ? [...treeUi.collapsed, id] : treeUi.collapsed.filter((c) => c !== id);
  saveCollapsed(treeUi.profile, treeUi.collapsed);
}

/** Opens every topic above `ids`, so a topic chosen elsewhere (the picker, a new subtopic) is not hidden. */
export function reveal(ancestorIds: number[]) {
  for (const id of ancestorIds) setCollapsed(id, false);
}

/** Forgets folds of topics that no longer exist, so a reused id does not start out folded. */
export function pruneCollapsed(existing: Set<number>) {
  const kept = treeUi.collapsed.filter((id) => existing.has(id));
  if (kept.length === treeUi.collapsed.length) return;
  treeUi.collapsed = kept;
  saveCollapsed(treeUi.profile, kept);
}
