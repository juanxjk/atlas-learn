// Links the project's skills into an agent's own folder, for agents that do not read
// `.agents/skills`: `node scripts/link-skills.mjs .<folder>`. The link is local and never
// committed, and being a link it is always in step. On Windows it is a junction, which needs no
// special rights.
import { existsSync, lstatSync, mkdirSync, realpathSync, symlinkSync, unlinkSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const fail = (message) => {
  console.error(message);
  process.exit(1);
};

const folder = process.argv[2] ?? "";
if (!/^\.[A-Za-z0-9_-]+$/.test(folder) || [".agents", ".git", ".github"].includes(folder.toLowerCase())) {
  fail("usage: node scripts/link-skills.mjs .<your agent's folder>");
}

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const source = join(root, ".agents", "skills");
const link = join(root, folder, "skills");

const found = lstatSync(link, { throwIfNoEntry: false });
if (found?.isSymbolicLink() && !existsSync(link)) {
  // Its target is gone (a junction keeps an absolute path, so moving the clone breaks it).
  unlinkSync(link);
} else if (found) {
  if (existsSync(link) && realpathSync(link) === realpathSync(source)) {
    console.log(`${folder}/skills is already linked`);
    process.exit(0);
  }
  fail(`${folder}/skills exists and is not a link to .agents/skills: move it away first`);
}

mkdirSync(dirname(link), { recursive: true });
if (process.platform === "win32") symlinkSync(source, link, "junction");
else symlinkSync(join("..", ".agents", "skills"), link, "dir");
console.log(`linked ${folder}/skills to .agents/skills`);
