// Code that did not start in the app runs only after the user says they read it. The tick is kept in memory, never saved,
// and belongs to one profile, one item, one revision and one text: a different item that reuses a number, a saved edit,
// or code replaced behind the same number is not covered by an earlier tick.
import type { CodeFile } from "../api";

/** cyrb53, a 53-bit hash, over every file, name and content, each written with its length first so no two sources spell the same. It tells sources apart so a tick is not reused for other code. */
export function sourceHash(files: CodeFile[]): string {
  let h1 = 0xdeadbeef;
  let h2 = 0x41c6ce57;
  const text = files.map((f) => `${f.name.length}:${f.name}${f.content.length}:${f.content}`).join("");
  for (let i = 0; i < text.length; i++) {
    const ch = text.charCodeAt(i);
    h1 = Math.imul(h1 ^ ch, 2654435761);
    h2 = Math.imul(h2 ^ ch, 1597334677);
  }
  h1 = Math.imul(h1 ^ (h1 >>> 16), 2246822507) ^ Math.imul(h2 ^ (h2 >>> 13), 3266489909);
  h2 = Math.imul(h2 ^ (h2 >>> 16), 2246822507) ^ Math.imul(h1 ^ (h1 >>> 13), 3266489909);
  return (4294967296 * (2097151 & h2) + (h1 >>> 0)).toString(16);
}

export const consentKey = (profile: string, id: number, revision: number, files: CodeFile[]) =>
  `code:${profile}:${id}:${revision}:${sourceHash(files)}`;
