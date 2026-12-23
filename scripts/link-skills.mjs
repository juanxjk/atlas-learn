// Links the project's skills into an agent's own folder, for agents that do not read
// `.agents/skills`: `node scripts/link-skills.mjs .<folder>`. The link is local and never
// committed, and being a link it is always in step. On Windows it is a junction, which needs no
// special rights.
//
// Linked folders are listed in `.agents/linked` (local, not committed). With no argument, every
// folder listed there gets its link back if it is missing.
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
const listed = existsSync(flags) ? readFileSync(flags, "utf8").split("\n").map((line) => line.trim()).filter(allowed) : [];
const asked = process.argv[2];
const folders = asked === undefined ? listed : [asked];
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
  if (!listed.includes(folder)) listed.push(folder);
}
writeFileSync(flags, listed.map((folder) => `${folder}\n`).join(""));
