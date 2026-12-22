// Asks before closing the window would lose text. The window's native close is prevented by Tauri as soon as
// this listens, so every close that loses nothing must go through: the API then destroys the window itself.
import { getCurrentWindow } from "@tauri-apps/api/window";
import { unsaved } from "./unsaved.svelte";

export type Loss = "editor";

export const closing = $state({ asked: false, error: "" });

/** What closing the window now would throw away. */
export function losses(): Loss[] {
  return unsaved.dirty ? ["editor"] : [];
}

/** If the check itself fails, the reader is asked rather than the text dropped. */
function safeLosses(): Loss[] {
  try {
    return losses();
  } catch {
    return ["editor"];
  }
}

export function closeRequested(event: { preventDefault(): void }) {
  closing.error = "";
  closing.asked = safeLosses().length > 0;
  if (closing.asked) event.preventDefault();
}

/** Closes for good. A failure leaves everything as it was, so the text stays guarded. */
export async function closeAnyway() {
  closing.error = "";
  try {
    await getCurrentWindow().destroy();
  } catch (e) {
    closing.error = String(e);
  }
}

export function watchClose() {
  // Outside the app (tests, a plain browser) there is no window to watch.
  try {
    getCurrentWindow().onCloseRequested(closeRequested).catch(console.error);
  } catch (e) {
    console.error(e);
  }
}
