// Which sidebar row is being renamed, getting a subtopic or showing its menu.
export const treeUi = $state({
  input: null as { id: number; kind: "rename" | "add" } | null,
  menu: null as number | null,
});

export function closeTreeUi() {
  treeUi.input = null;
  treeUi.menu = null;
}
