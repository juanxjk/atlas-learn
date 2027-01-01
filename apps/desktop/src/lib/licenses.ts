// The list of third-party licenses shown in About. The data is written by `pnpm licenses:gen`
// (packages and crates) and by hand (fonts); both are plain text and are shown as text only.
import generated from "./licenses.generated.json";
import extra from "./licenses.extra.json";

export type Entry = {
  name: string;
  version: string;
  kind: "npm" | "crate" | "asset";
  verified: boolean;
  note?: string;
};
export type Group = { license: string; entries: Entry[] };

/** `MIT/Apache-2.0` and `Apache-2.0 / MIT` mean the same as `MIT OR Apache-2.0`. */
export const normalize = (license: string) =>
  license
    .replace(/\s*\/\s*/g, " OR ")
    .replace(/\s+/g, " ")
    .trim() || "Unknown";

export function groups(
  data: {
    npm: Omit<Entry, "kind" | "verified">[] & { license: string }[];
    crates: { name: string; version: string; license: string }[];
  } = generated,
  assets: { name: string; version: string; license: string; verified: boolean; note?: string }[] = extra,
): Group[] {
  const map = new Map<string, Entry[]>();
  const add = (license: string, entry: Entry) => {
    const key = normalize(license);
    map.set(key, [...(map.get(key) ?? []), entry]);
  };
  for (const p of data.npm) add(p.license, { name: p.name, version: p.version, kind: "npm", verified: true });
  for (const c of data.crates) add(c.license, { name: c.name, version: c.version, kind: "crate", verified: true });
  for (const a of assets)
    add(a.license, { name: a.name, version: a.version, kind: "asset", verified: a.verified, note: a.note });
  return [...map.entries()]
    .map(([license, entries]) => ({ license, entries: entries.sort((a, b) => a.name.localeCompare(b.name)) }))
    .sort((a, b) => b.entries.length - a.entries.length || a.license.localeCompare(b.license));
}

/** Entries whose name or license contains `text`, ignoring case. */
export function filter(all: Group[], text: string): Group[] {
  const q = text.trim().toLowerCase();
  if (!q) return all;
  return all
    .map((g) => ({
      license: g.license,
      entries: g.license.toLowerCase().includes(q)
        ? g.entries
        : g.entries.filter((e) => e.name.toLowerCase().includes(q)),
    }))
    .filter((g) => g.entries.length);
}
