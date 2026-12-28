// Asks before closing the window would lose text. The window's native close is prevented by Tauri as soon as
// this listens, so every close that loses nothing must go through: the API then destroys the window itself.
import { getCurrentWindow } from "@tauri-apps/api/window";
import { drafts } from "./drafts.svelte";
import { scratch, STARTER, type Language } from "./scratch.svelte";
import { panelPending, storePanels, unsaved } from "./unsaved.svelte";

export type Loss = "editor" | "note" | "import" | "importing" | "exam" | "scratchpad" | "challenges";

export const closing = $state({ asked: false, error: "" });

/** What closing the window now would throw away. If the check itself fails, the reader is asked. */
export function losses(): Loss[] {
  try {
    const lost: Loss[] = [];
    if (unsaved.dirty) lost.push("editor");
    if (panelPending()) lost.push("note");
    if (unsaved.importing) lost.push("importing");
    else if (unsaved.pasted) lost.push("import");
    if (unsaved.exam) lost.push("exam");
    const languages = Object.keys(STARTER) as Language[];
    if (languages.some((l) => changed(scratch.source[l], STARTER[l], scratch.clean[l]))) lost.push("scratchpad");
    if (Object.entries(drafts.source).some(([key, text]) => changed(text, drafts.starter[key] ?? "")))
      lost.push("challenges");
    return lost;
  } catch (e) {
    console.error(e);
    return ["editor"];
  }
}

const lines = (text: string) => text.replace(/\r\n?/g, "\n");

/** Text worth a question: not blank, and not one of the texts that can be had again. */
function changed(text: string, ...had: string[]) {
  return text.trim() !== "" && !had.some((h) => lines(h) === lines(text));
}

/** If the check itself fails, the reader is asked rather than the text dropped. */
function safeLosses(): Loss[] {
  try {
    return losses();
  } catch {
    return ["editor"];
  }
}

export function closeRequested(event: { preventDefault(): void }): void | Promise<void> {
  closing.error = "";
  const ask = () => {
    closing.asked = losses().length > 0;
    if (closing.asked) event.preventDefault();
  };
  // A note typed in a highlight's panel is stored first. Tauri waits for the handler, so the event can still be
  // prevented afterwards. A note that could not be stored is asked about.
  if (!panelPending()) return ask();
  return storePanels().then(ask, (e) => {
    console.error(e);
    ask();
  });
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
