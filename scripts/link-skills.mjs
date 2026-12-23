// Links the project's skills into an agent's own folder, for agents that do not read
// `.agents/skills`: `node scripts/link-skills.mjs .<folder>`. The link is local and never
// committed, and being a link it is always in step. On Windows it is a junction, which needs no
// special rights.
//
// Linked folders are listed in `.agents/linked` (local, not committed), one per line with the date
// and commit of the last run that linked or checked it. With no argument, every folder listed there
// gets its link back if it is missing.
import { execFileSync } from "node:child_process";
import { existsSync, lstatSync, mkdirSync, readFileSync, realpathSync, symlinkSync, unlinkSync, writeFileSync } from "node:fs";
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
const listed = new Map();
for (const line of existsSync(flags) ? readFileSync(flags, "utf8").split("\n") : []) {
  const [folder, ...rest] = line.trim().split(/\s+/);
  if (allowed(folder)) listed.set(folder, rest.join(" "));
}
const commit = () => {
  try {
    return execFileSync("git", ["-C", root, "rev-parse", "--short", "HEAD"], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();
  } catch {
    return "unknown";
  }
};
const synced = `${new Date().toISOString().slice(0, 10)} ${commit()}`;
const asked = process.argv[2];
const folders = asked === undefined ? [...listed.keys()] : [asked];
if (!folders.length || !folders.every(allowed)) {
  fail("usage: node scripts/link-skills.mjs .<your agent's folder>");
}

for (const folder of folders) {
  const link = join(root, folder, "skills");
  const found = lstatSync(link, { throwIfNoEntry: false });
  if (found && existsSync(link) && realpathSync(link) === realpathSync(source)) {
    console.log(`${folder}/skills is already linked`);
  } else {
    // A link whose target is gone is replaced: a junction keeps an absolute path, so moving the
    // clone breaks it. Anything else is left alone.
    if (found?.isSymbolicLink() && !existsSync(link)) unlinkSync(link);
    else if (found) fail(`${folder}/skills exists and is not a link to .agents/skills: move it away first`);
    mkdirSync(dirname(link), { recursive: true });
    if (process.platform === "win32") symlinkSync(source, link, "junction");
    else symlinkSync(join("..", ".agents", "skills"), link, "dir");
    console.log(`linked ${folder}/skills to .agents/skills`);
  }
  listed.set(folder, synced);
}
writeFileSync(flags, [...listed].map(([folder, when]) => `${folder} ${when}`.trim() + "\n").join(""));
