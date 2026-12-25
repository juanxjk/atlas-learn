import { listen } from "@tauri-apps/api/event";

/**
 * Counts the times another program (an AI agent through MCP) wrote to the open profile. A screen
 * that shows stored data reads it again when the number changes, as long as that would not
 * replace something the user is editing.
 */
export const outside = $state({ count: 0 });

let told = () => {};

/** A save that finished after its editor was left: screens read again, as after an outside write. */
export function lateWrite() {
  outside.count += 1;
  told();
}

/** Calls `onChange` after each outside write. Returns what stops listening. */
export function listenForOutsideWrites(onChange: () => void): () => void {
  let stopped = false;
  let stop: (() => void) | undefined;
  told = onChange;
  listen("data-changed", () => {
    outside.count += 1;
    onChange();
  })
    .then((off) => (stopped ? off() : (stop = off)))
    .catch(() => {
      // Without the event the lists refresh when the user moves around, as before.
    });
  return () => {
    stopped = true;
    told = () => {};
    stop?.();
  };
}
