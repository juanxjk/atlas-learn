// Guards navigation while the editor holds text that has not been saved.
// `pasted` is text pasted on the Import screen that was not imported: leaving that screen loses it.
// `importing` is set while pasted text is being imported: leaving does not stop that.
// `discards` makes an editor that stayed open after a Discard raise `dirty` again: its effect reads it.
export const unsaved = $state({ dirty: false, pasted: false, importing: false, pending: null as (() => void) | null, discards: 0 });

/**
 * Runs `action` now, or after the user agrees to discard their changes. An action that stays on the screen
 * says `stays`, so pasted text, which it does not lose, asks nothing.
 */
export function leave(action: () => void, stays = false) {
  if (unsaved.dirty || ((unsaved.pasted || unsaved.importing) && !stays)) unsaved.pending = action;
  else action();
}

export function discard() {
  const action = unsaved.pending;
  unsaved.dirty = false;
  unsaved.pasted = false;
  unsaved.pending = null;
  unsaved.discards += 1;
  action?.();
}
