#!/usr/bin/env node
// The one place the app version is kept: the VERSION file (plain M.m.p).
//   node scripts/version.mjs check            fail if a copy differs from VERSION
//   node scripts/version.mjs sync             write VERSION into every copy
//   node scripts/version.mjs bump <part|X.Y.Z> part is major, minor or patch; then sync
//   node scripts/version.mjs print            the build version: M.m.p, plus +<hash> unless this
//                                             commit is tagged vM.m.p with no changed or new file
//                                             (see ATLAS_RELEASE in channel_rule.rs)
// apps/desktop/src-tauri/channel_rule.rs applies the same rule for the number shown in the app.
import { execFileSync } from "node:child_process";
import { readFileSync, realpathSync, writeFileSync } from "node:fs";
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

/** Git's answer about this source tree, or null when it cannot say. */
function git(...args) {
  try {
    return execFileSync("git", ["--no-optional-locks", ...args], { cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();
  } catch {
    return null;
  }
}

function print() {
  const v = version();
  const given = process.env.ATLAS_BUILD_VERSION;
  if (given?.includes("+")) return given;
  const hash = (process.env.GITHUB_SHA || git("rev-parse", "HEAD") || "").slice(0, 7);
  const onTag = process.env.GITHUB_REF_TYPE === "tag" && process.env.GITHUB_REF_NAME === `v${v}`;
  const tagged = onTag || (git("tag", "--points-at", "HEAD") ?? "").split("\n").includes(`v${v}`);
  // A source tree unpacked inside some other repository says nothing about itself.
  const top = git("rev-parse", "--show-toplevel");
  const own = top !== null && realpathSync(top) === realpathSync(root);
  if (process.env.ATLAS_RELEASE === "1" && (tagged || !own)) return v;
  if (own && hash && tagged && git("status", "--porcelain", "--untracked-files=normal") === "") return v;
  return `${v}+${hash || "unknown"}`;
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
