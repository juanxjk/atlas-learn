// Guards navigation while the editor holds text that has not been saved.
export const unsaved = $state({ dirty: false, pending: null as (() => void) | null });

/** Runs `action` now, or after the user agrees to discard their changes. */
export function leave(action: () => void) {
  if (unsaved.dirty) unsaved.pending = action;
  else action();
}

export function discard() {
  const action = unsaved.pending;
  unsaved.dirty = false;
  unsaved.pending = null;
  action?.();
}
