#!/usr/bin/env node
// The one place the app version is kept: the VERSION file (plain M.m.p).
//   node scripts/version.mjs check            fail if a copy differs from VERSION
//   node scripts/version.mjs sync             write VERSION into every copy
//   node scripts/version.mjs bump <part|X.Y.Z> part is major, minor or patch; then sync
//   node scripts/version.mjs print            the build version: M.m.p, plus +<hash> unless this
//                                             commit is tagged vM.m.p (or ATLAS_RELEASE=1)
// apps/desktop/src-tauri/build.rs applies the same rule for the number shown in the app.
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const file = (p) => join(root, p);
const SEMVER = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;
const LOCKED = ["atlas-archive", "atlas-core", "atlas-github", "atlas-learn", "atlas-mcp", "atlas-runner", "atlas-video"];

const read = (p) => readFileSync(file(p), "utf8");
const version = () => {
  const v = read("VERSION").trim();
  if (!SEMVER.test(v)) throw new Error(`VERSION must be plain M.m.p, found "${v}"`);
  return v;
};

/** Every copy, as [path, current value, function that writes `v` into the text]. */
function copies() {
  const json = (p, re) => [p, read(p).match(re)?.[1], (v) => read(p).replace(re, (m, old) => m.replace(old, v))];
  const toml = (p) => json(p, /\[workspace\.package\][^[]*?\nversion = "([^"]+)"/);
  const lock = read("Cargo.lock");
  const locked = LOCKED.map((name) => {
    const re = new RegExp(`(name = "${name}"\\nversion = ")([^"]+)(")`);
    return ["Cargo.lock:" + name, lock.match(re)?.[2], null, re];
  });
  return [
    toml("Cargo.toml"),
    json("apps/desktop/package.json", /^\s*"version": "([^"]+)"/m),
    json("apps/desktop/src-tauri/tauri.conf.json", /^\s*"version": "([^"]+)"/m),
    ...locked,
  ];
}

function mismatches() {
  const v = version();
  return copies().filter(([, cur]) => cur !== v).map(([name, cur]) => `${name} has ${cur ?? "no version"}, VERSION is ${v}`);
}

function sync() {
  const v = version();
  for (const [name, , write] of copies()) {
    if (write) writeFileSync(file(name), write(v));
  }
  let lock = read("Cargo.lock");
  for (const name of LOCKED) lock = lock.replace(new RegExp(`(name = "${name}"\\nversion = ")[^"]+(")`), `$1${v}$2`);
  writeFileSync(file("Cargo.lock"), lock);
}

function git(...args) {
  try {
    return execFileSync("git", args, { cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();
  } catch {
    return "";
  }
}

function print() {
  const v = version();
  if (process.env.ATLAS_RELEASE === "1") return v;
  const hash = (process.env.GITHUB_SHA || git("rev-parse", "HEAD")).slice(0, 7);
  const tags = git("tag", "--points-at", "HEAD").split("\n");
  if (!hash || tags.includes(`v${v}`) || process.env.GITHUB_REF_NAME === `v${v}`) return v;
  return `${v}+${hash}`;
}

const [command, arg] = process.argv.slice(2);
try {
  if (command === "print") console.log(print());
  else if (command === "check") {
    const bad = mismatches();
    if (bad.length) throw new Error(`${bad.join("\n")}\nRun: node scripts/version.mjs sync`);
  } else if (command === "sync") sync();
  else if (command === "bump") {
    const [maj, min, pat] = version().split(".").map(Number);
    const next = { major: `${maj + 1}.0.0`, minor: `${maj}.${min + 1}.0`, patch: `${maj}.${min}.${pat + 1}` }[arg] ?? arg;
    if (!SEMVER.test(next ?? "")) throw new Error("usage: bump major|minor|patch|X.Y.Z");
    writeFileSync(file("VERSION"), `${next}\n`);
    sync();
    console.log(next);
  } else throw new Error("usage: version.mjs check|sync|bump <part|X.Y.Z>|print");
} catch (e) {
  console.error(e.message);
  process.exit(1);
}
