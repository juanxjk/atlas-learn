// What the list of a topic needs to delete one item: the name of its button, and where "Deleted" goes.
import type { Content } from "../api";
import { shownText } from "../ui/shownText";

/** What names an item in the list: its title, or the start of its front or prompt. */
export function itemName(content: Content): string {
  const text = "title" in content ? content.title : content.type === "card" ? content.front : content.prompt;
  return shownText(text.trim().split("\n")[0], 60);
}

/**
 * The position in the list of the cards that are left before which the placeholder of a deleted card
 * is drawn. When it was the last one, nothing is at that position: the list draws it after the end.
 */
export const deletedAt = (was: number, left: number) => (was < left ? was : -1);
