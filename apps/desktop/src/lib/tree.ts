// Helpers over the topic tree.
import type { Topic } from "./api";

export type Entry = { id: number; path: string; parent: number | null };

export function flatten(topics: Topic[], parent: Entry | null = null): Entry[] {
  return topics.flatMap((topic) => {
    const entry = {
      id: topic.id,
      path: parent ? `${parent.path} > ${topic.name}` : topic.name,
      parent: parent?.id ?? null,
    };
    return [entry, ...flatten(topic.children, entry)];
  });
}

/** Places a topic can move or merge to: anywhere outside itself and its subtopics. */
export function destinations(topics: Topic[], topic: Topic): Entry[] {
  const inside = new Set(flatten([topic]).map((e) => e.id));
  return flatten(topics).filter((e) => !inside.has(e.id));
}
