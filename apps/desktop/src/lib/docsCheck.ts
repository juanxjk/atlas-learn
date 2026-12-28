// Checks on the technical documentation in `docs/`, which is public: its links and anchors must resolve and
// nothing private may slip in. Used by `docs.test.ts`.

/** Words and shapes that show private notes, local places or contacts. Branch names are private too. */
export const PRIVATE =
  /plans-[a-z]|\bdocumentation`? branch|\/Users\/|\/home\/|[A-Za-z]:\\+Users|\b(?:feat|fix|chore)\/[a-z]|[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}/;

/** Text allowed to match, per file, because it is meant to be there. */
export const ALLOWED: Record<string, string[]> = {};

/** The text without code fences and code spans, where brackets and paths are just characters. */
export function withoutCode(source: string): string {
  return source
    .replace(/^( {0,3})(`{3,}|~{3,})[^\n]*\n[\s\S]*?(?:^\1\2[`~]*[ \t]*$|(?![\s\S]))/gm, "")
    .replace(/`[^`\n]*`/g, "");
}

/** The anchor GitHub gives a heading. */
export function slug(heading: string): string {
  return heading
    .trim()
    .toLowerCase()
    .replace(/[`*_]/g, "")
    .replace(/[^\p{L}\p{N}\s-]/gu, "")
    .replace(/\s/g, "-");
}

/** The anchors of a file, one per heading, numbered the way GitHub does when two repeat. */
export function anchors(source: string): Set<string> {
  const seen = new Map<string, number>();
  const out = new Set<string>();
  for (const m of withoutCode(source).matchAll(/^#{1,6}\s+(.+)$/gm)) {
    const base = slug(m[1]);
    const n = seen.get(base) ?? 0;
    seen.set(base, n + 1);
    out.add(n === 0 ? base : `${base}-${n}`);
  }
  return out;
}

/** Problems in one file: links to a missing file or anchor. External links are not followed. */
export function brokenLinks(name: string, files: Record<string, string>): string[] {
  const problems: string[] = [];
  for (const m of withoutCode(files[name] ?? "").matchAll(/\]\(([^)\s]+)\)/g)) {
    const target = m[1];
    if (/^[a-z][a-z0-9+.-]*:/i.test(target)) continue;
    const [file, anchor] = target.split("#");
    const other = file === "" ? name : file;
    if (!(other in files)) problems.push(`${name}: ${target} (no such file)`);
    else if (anchor !== undefined && !anchors(files[other]).has(anchor))
      problems.push(`${name}: ${target} (no such heading)`);
  }
  return problems;
}

/** Private words in one file, minus what the file is allowed to say. */
export function privateWords(name: string, source: string): string[] {
  const allowed = ALLOWED[name] ?? [];
  return source.split("\n").flatMap((line, i) => {
    const hit = line.match(PRIVATE);
    return hit && !allowed.some((a) => line.includes(a)) ? [`${name}:${i + 1}: ${hit[0]}`] : [];
  });
}
