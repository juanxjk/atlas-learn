// Helpers over the topic tree.
import type { Topic } from "../api";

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

/** A topic and the names from the broadest group down to it. Names stay whole: never split a joined path. */
export type TopicPath = { id: number; names: string[] };

export function paths(topics: Topic[], above: string[] = []): TopicPath[] {
  return topics.flatMap((topic) => {
    const names = [...above, topic.name];
    return [{ id: topic.id, names }, ...paths(topic.children, names)];
  });
}

/** The ids above a topic, from the top level down to its parent. Empty if it is at the top or not in the tree. */
export function ancestors(topics: Topic[], id: number): number[] {
  const walk = (list: Topic[]): number[] | null => {
    for (const topic of list) {
      if (topic.id === id) return [];
      const below = walk(topic.children);
      if (below) return [topic.id, ...below];
    }
    return null;
  };
  return walk(topics) ?? [];
}

/** A topic with the list it is in and its place there, so a menu knows whether it can move up or down. */
export function locate(topics: Topic[], id: number): { topic: Topic; siblings: Topic[]; index: number } | null {
  for (const [index, topic] of topics.entries()) {
    if (topic.id === id) return { topic, siblings: topics, index };
    const below = locate(topic.children, id);
    if (below) return below;
  }
  return null;
}
