// Narrowing the list of a topic by type and by text. Pure functions; nothing here touches the page.
import type { Content, Item } from "../api";
import { plain } from "../ui/commandPicker";
import { parseMarkers } from "../markdown/highlightSyntax";

export type ItemType = Content["type"];

/** The types in the order the filter shows them. */
export const ITEM_TYPES: ItemType[] = ["note", "card", "multiple_choice", "code", "drawing", "challenge"];

/** A note as it is read: highlighted words without their `==` and attributes. */
function unmarked(body: string): string {
  let out = "";
  let at = 0;
  for (const m of parseMarkers(body)) {
    out += body.slice(at, m.from) + body.slice(m.textFrom, m.textTo);
    at = m.to;
  }
  return out + body.slice(at);
}

/** The texts of an item that a search looks in: what the list shows of it, its answer included. */
function texts(c: Content): string[] {
  switch (c.type) {
    case "note":
      return [c.title, unmarked(c.body), ...(c.tags ?? [])];
    case "card":
      return [c.front, c.back, ...(c.tags ?? [])];
    case "multiple_choice":
      return [c.prompt, ...c.options.flatMap((o) => [o.text, o.explanation ?? ""]), ...(c.tags ?? [])];
    case "code":
      return [c.title, c.description, ...c.files];
    case "drawing":
      return [c.title];
    case "challenge":
      return [c.title, c.prompt];
  }
}

/**
 * The items of the chosen type that hold every word of the query, ignoring case and accents. The order is kept.
 * The result is a function, so that the texts are prepared once and not on every key press.
 */
export function topicFilter(items: Item[]): (query: string, type: ItemType | "all") => Item[] {
  const index = items.map((item) => ({ item, text: plain(texts(item.content).join("\n")) }));
  return (query, type) => {
    const words = plain(query).split(/\s+/).filter(Boolean);
    return index
      .filter((e) => (type === "all" || e.item.content.type === type) && words.every((w) => e.text.includes(w)))
      .map((e) => e.item);
  };
}
