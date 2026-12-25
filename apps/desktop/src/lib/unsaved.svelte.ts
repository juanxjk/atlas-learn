import { tick } from "svelte";

// Guards navigation while the editor holds text that has not been saved.
// `pasted` is text pasted on the Import screen that was not imported: leaving that screen loses it.
// `importing` is set while pasted text is being imported: leaving does not stop that.
// `exam` is an exam that was started and not submitted: leaving its screen loses the answers.
// `discards` makes an editor that stayed open after a Discard raise `dirty` again: its effect reads it.
export const unsaved = $state({ dirty: false, pasted: false, importing: false, exam: false, pending: null as (() => void) | null, discards: 0 });

// A highlight's panel may hold a note that was typed and not stored. It is not discarded and not asked about: every way
// out stores it first. `pending` also covers a write of it that is still running; `store` resolves to false when it
// could not be stored, and the panel then stays with what was typed.
export type PanelNote = { pending: () => boolean; store: () => Promise<boolean> };
const panels = new Set<PanelNote>();

/** Registers a panel. Returns what takes it away again. */
export function holdPanel(panel: PanelNote): () => void {
  panels.add(panel);
  return () => void panels.delete(panel);
}

export const panelPending = () => [...panels].some((panel) => panel.pending());

/** Stores what the panels hold. False when one could not be stored. */
export async function storePanels(): Promise<boolean> {
  for (const panel of [...panels]) if (panel.pending() && !(await panel.store())) return false;
  // An editor counts the stored note as its own unsaved change in an effect, which must run before anything asks.
  await tick();
  return true;
}

/** Runs `action` once no panel holds a note: at once when none does, and not at all when one could not be stored. */
export function afterPanels(action: () => void) {
  if (!panelPending()) return action();
  void storePanels().then((stored) => stored && action());
}

/**
 * Runs `action` now, or after the user agrees to discard their changes. An action that stays on the screen
 * says `stays`, so pasted text, a running import and an exam,
 * which it does not lose, ask nothing.
 */
export function leave(action: () => void, stays = false) {
  afterPanels(() => {
    if (unsaved.dirty || ((unsaved.pasted || unsaved.importing || unsaved.exam) && !stays)) unsaved.pending = action;
    else action();
  });
}

export function discard() {
  const action = unsaved.pending;
  unsaved.dirty = false;
  unsaved.pasted = false;
  unsaved.exam = false;
  unsaved.pending = null;
  unsaved.discards += 1;
  action?.();
}
