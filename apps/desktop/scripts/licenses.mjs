// Writes src/lib/licenses.generated.json: every npm package and Rust crate that ships in the app.
// Run it by hand with `pnpm licenses:gen` after changing dependencies. It reads local lockfiles
// and installed packages only, and never touches the network.
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const desktop = join(here, "..");
const root = join(desktop, "..", "..");
const lib = join(desktop, "src", "lib");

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
for (const [license, list] of Object.entries(byLicense)) {
  for (const pkg of list) {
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
  crates.push({ name: clean(p.name), version: clean(p.version), license: clean(fixed?.license ?? p.license ?? "Unknown") });
}

const order = (a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version);
const out = { npm: [...npm.values()].sort(order), crates: crates.sort(order) };
writeFileSync(join(lib, "licenses.generated.json"), JSON.stringify(out, null, 1) + "\n");
console.log(`${out.npm.length} npm packages, ${out.crates.length} crates`);
