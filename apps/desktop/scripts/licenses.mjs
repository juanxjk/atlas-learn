// Writes src/lib/settings/licenses.generated.json: every npm package and Rust crate that ships in the app.
// It also writes src/lib/settings/licenses.texts.generated.txt, the full license texts, and fails when one is
// missing. Run it by hand with `pnpm licenses:gen` after changing dependencies. It reads local lockfiles
// and installed packages only, and never touches the network.
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const desktop = join(here, "..");
const root = join(desktop, "..", "..");
const lib = join(desktop, "src", "lib", "settings");

/** Names and licenses come from package files: one line, no control characters, bounded. */
const clean = (value) =>
  String(value ?? "")
    .replace(/[\u0000-\u001f\u007f-\u009f‪-‮⁦-⁩]/g, " ")
    .trim()
    .slice(0, 200);

const run = (command, args, cwd) =>
  execFileSync(command, args, { cwd, encoding: "utf8", maxBuffer: 256 * 1024 * 1024 });

const overrides = JSON.parse(readFileSync(join(lib, "licenses.overrides.json"), "utf8"));

// npm: production dependencies only. Dev tools are not shipped.
const byLicense = JSON.parse(run("pnpm", ["licenses", "list", "--prod", "--json"], desktop));
const npm = new Map();
const dirs = new Map(); // "name version" -> folders of that package
for (const [license, list] of Object.entries(byLicense)) {
  for (const pkg of list) {
    for (const path of pkg.paths) {
      const { version } = JSON.parse(readFileSync(join(path, "package.json"), "utf8"));
      dirs.set(`${pkg.name} ${version}`, [path]);
    }
    for (const version of pkg.versions) {
      const id = `${pkg.name}@${version}`;
      const fixed = overrides[id];
      npm.set(id, { name: clean(pkg.name), version: clean(version), license: clean(fixed?.license ?? license) });
    }
  }
}

// Rust: what the app is built from (normal and build dependencies, not test-only ones).
const meta = JSON.parse(run("cargo", ["metadata", "--format-version", "1", "--locked"], root));
const packages = new Map(meta.packages.map((p) => [p.id, p]));
const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
const app = meta.packages.find((p) => p.name === "atlas-learn");
const seen = new Set();
const queue = [app.id];
while (queue.length) {
  const id = queue.pop();
  if (seen.has(id)) continue;
  seen.add(id);
  for (const dep of nodes.get(id)?.deps ?? []) {
    if (dep.dep_kinds.some((k) => k.kind === null || k.kind === "build")) queue.push(dep.pkg);
  }
}
const crates = [];
for (const id of seen) {
  const p = packages.get(id);
  if (!p.source) continue; // the project's own crates
  const fixed = overrides[`${p.name}@${p.version}`];
  dirs.set(`${p.name} ${p.version}`, [dirname(p.manifest_path)]);
  crates.push({
    name: clean(p.name),
    version: clean(p.version),
    license: clean(fixed?.license ?? p.license ?? "Unknown"),
  });
}

const order = (a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version);
const out = { npm: [...npm.values()].sort(order), crates: crates.sort(order) };

// Full texts. A package's own license and notice files, plus the text kept in licenses/ for one that ships none
// (or only a pointer to it) (sources.json says which and where it came from). Fonts and vendored code name theirs.
const LICENSE_FILE = /^(licen[cs]e|copying|copyright|notice|unlicense)([-_.].*)?$/i;
const CODE = /\.(c|h|js|ts|rs|json|sh|py|spdx)$/i;
const kept = join(desktop, "licenses");
const sources = JSON.parse(readFileSync(join(kept, "sources.json"), "utf8"));
const covers = (pattern, name) => (pattern.endsWith("*") ? name.startsWith(pattern.slice(0, -1)) : name === pattern);

/** Same text, one block. Control and direction-changing characters are dropped. */
const tidy = (text) =>
  text
    .replace(/\r\n?/g, "\n")
    .replace(/[\u0000-\u0008\u000b-\u001f\u007f-\u009f\u202a-\u202e\u2066-\u2069\ufeff]/g, "")
    .replace(/[ \t]+$/gm, "")
    .trim();

const texts = new Map(); // text -> the entries it applies to
const add = (id, file) => {
  const text = tidy(readFileSync(file, "utf8"));
  if (!text) throw new Error(`Empty license file: ${file}`);
  texts.set(text, (texts.get(text) ?? new Set()).add(id));
};

const missing = [];
for (const { name, version } of [...out.npm, ...out.crates]) {
  const id = `${name} ${version}`;
  const own = (dirs.get(id) ?? []).flatMap((dir) =>
    existsSync(dir)
      ? readdirSync(dir, { withFileTypes: true })
          .filter((f) => f.isFile() && LICENSE_FILE.test(f.name) && !CODE.test(f.name))
          .map((f) => join(dir, f.name))
          .sort()
      : [],
  );
  const added = sources.filter((s) => s.covers?.some((c) => covers(c, name))).map((s) => join(kept, s.file));
  const files = [...own, ...added];
  if (!files.length) missing.push(id);
  for (const file of files) add(id, file);
}
if (missing.length) throw new Error(`No license text for: ${missing.join(", ")}. Add it under licenses/.`);

const extra = JSON.parse(readFileSync(join(lib, "licenses.extra.json"), "utf8"));
for (const asset of extra) {
  for (const file of asset.texts) add(`${asset.name} (${asset.version})`, join(kept, file));
}

const rule = "=".repeat(72);
const blocks = [...texts]
  .map(([text, ids]) => ({ head: [...ids].sort().join("\n"), text }))
  .sort((a, b) => (a.head < b.head ? -1 : 1));
const own = { head: "Atlas Learn (AGPL-3.0-or-later)", text: tidy(readFileSync(join(root, "LICENSE"), "utf8")) };

writeFileSync(join(lib, "licenses.generated.json"), JSON.stringify(out, null, 1) + "\n");
writeFileSync(
  join(lib, "licenses.texts.generated.txt"),
  [own, ...blocks].map((b) => `${rule}\n${b.head}\n${rule}\n\n${b.text}\n`).join("\n"),
);
console.log(`${out.npm.length} npm packages, ${out.crates.length} crates, ${blocks.length} license texts`);
