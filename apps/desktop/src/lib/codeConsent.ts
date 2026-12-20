// Code that did not start in the app runs only after the user says they read it. The tick is kept in memory, never saved,
// and belongs to one profile, one item, one revision and one text: a different item that reuses a number, a saved edit,
// or code replaced behind the same number is not covered by an earlier tick.
import type { CodeFile } from "./api";

/** FNV-1a over every file, name and content, each written with its length first so no two sources spell the same. This tells two sources apart; it is not a security check. */
export function sourceHash(files: CodeFile[]): string {
  let hash = 0x811c9dc5;
  for (const char of files.map((f) => `${f.name.length}:${f.name}${f.content.length}:${f.content}`).join("")) {
    hash ^= char.codePointAt(0)!;
    hash = Math.imul(hash, 0x01000193) >>> 0;
  }
  return hash.toString(16);
}

export const consentKey = (profile: string, id: number, revision: number, files: CodeFile[]) =>
  `code:${profile}:${id}:${revision}:${sourceHash(files)}`;
