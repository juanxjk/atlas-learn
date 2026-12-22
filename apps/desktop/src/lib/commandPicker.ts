// The command picker: which key opens it and how typing narrows the list.
import type { Key } from "./shortcuts";

export type Command = { id: string; label: string; hint?: string; run: () => void };

/** Cmd+K on a Mac, Ctrl+K elsewhere. It opens the picker even while typing in a field. */
export const isPickerChord = (event: Key, mac: boolean) =>
  event.key.toLowerCase() === "k" &&
  (mac ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey) &&
  !event.altKey &&
  !event.shiftKey &&
  !event.repeat &&
  !event.isComposing;

/** Text without case and accents, for searching. */
export const plain = (text: string) =>
  text
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase();

/** Lower is better; null when the query does not match. A run of the query beats letters spread out. */
function score(label: string, query: string): number | null {
  const at = label.indexOf(query);
  if (at >= 0) return at;
  let from = 0;
  for (const letter of query) {
    from = label.indexOf(letter, from) + 1;
    if (from === 0) return null;
  }
  return 1000 + label.length;
}

/** The commands that match the query, best first. Ties keep the order given. No query keeps them all. */
export function filterCommands(commands: Command[], query: string): Command[] {
  const words = plain(query).split(/\s+/).filter(Boolean);
  if (!words.length) return commands;
  const ranked: { command: Command; rank: number; order: number }[] = [];
  commands.forEach((command, order) => {
    const label = plain(`${command.label} ${command.hint ?? ""}`);
    let rank = 0;
    for (const word of words) {
      const s = score(label, word);
      if (s === null) return;
      rank += s;
    }
    ranked.push({ command, rank, order });
  });
  return ranked.sort((a, b) => a.rank - b.rank || a.order - b.order).map((r) => r.command);
}
