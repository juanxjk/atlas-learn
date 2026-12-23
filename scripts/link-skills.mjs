// Links the project's skills into an agent's own folder, for agents that do not read
// `.agents/skills`: `node scripts/link-skills.mjs .<folder>`. The link is local and never
// committed, and being a link it is always in step. On Windows it is a junction, which needs no
// special rights.
//
// Linked folders are listed in `.agents/linked` (local, not committed), one per line with the date
// and commit of the last run that linked or checked it. With no argument, every folder listed there
// gets its link back if it is missing.
import { execFileSync } from "node:child_process";
import { existsSync, lstatSync, mkdirSync, readdirSync, readFileSync, readlinkSync, realpathSync, rmSync, symlinkSync, unlinkSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const fail = (message) => {
  console.error(message);
  process.exit(1);
};

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const source = join(root, ".agents", "skills");
const flags = join(root, ".agents", "linked");

const allowed = (folder) =>
  /^\.[A-Za-z0-9_-]+$/.test(folder) && ![".agents", ".git", ".github"].includes(folder.toLowerCase());
// Folder to the rest of its line.
const readList = () => {
  const list = new Map();
  for (const line of existsSync(flags) ? readFileSync(flags, "utf8").split("\n") : []) {
    const [folder, ...rest] = line.trim().split(/\s+/);
    if (allowed(folder)) list.set(folder, rest.join(" "));
  }
  return list;
};
const commit = () => {
  try {
    return execFileSync("git", ["-C", root, "rev-parse", "--short", "HEAD"], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();
  } catch {
    return "unknown";
  }
};
const synced = `${new Date().toISOString().slice(0, 10)} ${commit()}`;
const args = process.argv.slice(2);
const folders = args.length ? args : [...readList().keys()];
if (args.length > 1 || !folders.every(allowed)) fail("usage: node scripts/link-skills.mjs .<your agent's folder>");
if (!folders.length) fail("nothing is set up here yet: node scripts/link-skills.mjs .<your agent's folder>");

const linked = (link) => existsSync(link) && realpathSync(link) === realpathSync(source);

/** Links one folder, or says why it cannot. */
function setUp(folder) {
  const parent = join(root, folder);
  const link = join(parent, "skills");
  mkdirSync(parent, { recursive: true });
  // Through a linked folder the link would land outside the repository and point nowhere.
  if (realpathSync(parent) !== join(realpathSync(root), folder)) return `${folder} is itself a link: nothing was changed`;
  let found = lstatSync(link, { throwIfNoEntry: false });
  if (found && linked(link)) {
    console.log(`${folder}/skills is already linked`);
    return "";
  }
  // Replaced: our own link whose target is gone (a junction keeps an absolute path, so moving the
  // clone breaks it), and a folder left behind holding only Finder's file. Anything else stays.
  if (found?.isSymbolicLink() && !existsSync(link) && /\.agents[\\/]skills[\\/]?$/.test(readlinkSync(link))) unlinkSync(link);
  else if (found?.isDirectory() && readdirSync(link).join() === ".DS_Store") rmSync(link, { recursive: true });
  else if (found) return `${folder}/skills exists and is not a link to .agents/skills: move it away first`;
  try {
    if (process.platform === "win32") symlinkSync(source, link, "junction");
    else symlinkSync(join("..", ".agents", "skills"), link, "dir");
  } catch (error) {
    // Another run may have just made it.
    if (error.code !== "EEXIST" || !linked(link)) return `${folder}/skills: ${error.message}`;
  }
  console.log(`linked ${folder}/skills to .agents/skills`);
  return "";
}

const done = [];
for (const folder of folders) {
  const problem = setUp(folder);
  if (problem) {
    console.error(problem);
    process.exitCode = 1;
  } else done.push(folder);
}
if (done.length) {
  // Read again just before writing, so a run at the same time keeps its line.
  const list = readList();
  for (const folder of done) list.set(folder, synced);
  writeFileSync(flags, [...list].map(([folder, when]) => `${folder} ${when}`.trim() + "\n").join(""));
}
