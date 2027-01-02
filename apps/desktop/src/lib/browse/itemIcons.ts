import CircleQuestionMark from "@lucide/svelte/icons/circle-question-mark";
import FileCode from "@lucide/svelte/icons/file-code";
import Layers from "@lucide/svelte/icons/layers";
import PenLine from "@lucide/svelte/icons/pen-line";
import StickyNote from "@lucide/svelte/icons/sticky-note";
import Trophy from "@lucide/svelte/icons/trophy";
import type { ItemType } from "./topicFilter";

/** The icon of each type of item, the same in the header of an item and in the filter of a topic. */
export const ITEM_ICONS: Record<ItemType, typeof StickyNote> = {
  note: StickyNote,
  card: Layers,
  multiple_choice: CircleQuestionMark,
  code: FileCode,
  drawing: PenLine,
  challenge: Trophy,
};
