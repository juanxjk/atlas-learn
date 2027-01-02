// The editable copy of a code item, and what to save from it. Names, sizes and
// counts are checked by the backend; the limit here only disables a button.
import type { CodeContent } from "../api";
import type { Key } from "../i18n/en";

export const MAX_FILES = 20;
/** Characters, as `core` counts them. */
const MAX_FILE_NAME = 100;

/** `id` follows a file through renames; it is not saved. */
export type DraftFile = { id: number; name: string; content: string };
export type CodeDraft = { title: string; description: string; tags: string[]; files: DraftFile[] };

const empty: CodeContent = {
  type: "code",
  title: "",
  description: "",
  tags: [],
  files: [{ name: "main.lua", content: "" }],
};

export function toDraft(item: CodeContent = empty): CodeDraft {
  return {
    title: item.title,
    description: item.description,
    tags: [...item.tags],
    files: item.files.map((file, id) => ({ id, ...file })),
  };
}

/** The extension of a name with its dot, or none: `Makefile`, `.env` and `main.` have none. One over 80 characters is none, so a new name stays within 100. */
function extension(name: string): string {
  const dot = name.lastIndexOf(".");
  const ext = dot > 0 ? name.slice(dot) : "";
  return ext.length > 1 && [...ext].length <= 80 && !/\s/.test(ext) ? ext : "";
}

/** A name starting `base`, `base-2`, `base-3`... that no other file has, ignoring case. */
function freeName(files: DraftFile[], base: string, ext: string, except?: DraftFile): string {
  const taken = new Set(files.filter((f) => f !== except).map((f) => f.name.toLowerCase()));
  let name = `${base}${ext}`;
  for (let n = 2; taken.has(name.toLowerCase()); n++) name = `${base}-${n}${ext}`;
  return name;
}

/** A new file is named like the first one, `untitled.lua` beside `main.lua`, so it is the same language. */
export function newFile(files: DraftFile[]): DraftFile {
  const ext = extension(files[0]?.name ?? "") || ".txt";
  return { id: Math.max(-1, ...files.map((f) => f.id)) + 1, name: freeName(files, "untitled", ext), content: "" };
}

/** The language a file name can run in, by its extension, or null. Nothing else is guessed: a look-alike name is not run. */
export function runLanguage(name: string): "lua" | "javascript" | null {
  const ext = extension(name).toLowerCase();
  if (ext === ".lua") return "lua";
  return ext === ".js" || ext === ".mjs" || ext === ".cjs" ? "javascript" : null;
}

/** Makes the first file of a new item the given language: `main.lua` or `main.js`. A name already taken gets `-2`. */
export function setFirstLanguage(files: DraftFile[], language: "lua" | "javascript") {
  const first = files[0];
  if (first) first.name = freeName(files, "main", language === "lua" ? ".lua" : ".js", first);
}

/**
 * The line break to save a text with: the editor itself only keeps the lines, and joins them all with one break.
 * Null when the text mixes breaks or has a lone carriage return, so it could not be saved back exactly.
 */
export function lineBreak(text: string): "\r\n" | "\n" | null {
  const count = (pattern: RegExp) => text.match(pattern)?.length ?? 0;
  const [crlf, cr, lf] = [count(/\r\n/g), count(/\r/g), count(/\n/g)];
  if (cr !== crlf) return null;
  if (crlf === 0) return "\n";
  return crlf === lf ? "\r\n" : null;
}

export function fromDraft(draft: CodeDraft): CodeContent {
  return {
    type: "code",
    tags: [...draft.tags],
    title: draft.title,
    description: draft.description,
    files: draft.files.map(({ name, content }) => ({ name, content })),
  };
}

/** A file is unsaved when it is new or its name or text differs from the one that was opened. */
export function fileChanged(opened: CodeDraft, file: DraftFile): boolean {
  const was = opened.files.find((f) => f.id === file.id);
  return !was || was.name !== file.name || was.content !== file.content;
}

/** Whether anything differs from what was opened. Compares files one by one, not the whole draft as text. */
export function draftChanged(opened: CodeDraft, draft: CodeDraft): boolean {
  return (
    draft.title !== opened.title ||
    draft.description !== opened.description ||
    draft.tags.length !== opened.tags.length ||
    draft.tags.some((tag, i) => tag !== opened.tags[i]) ||
    draft.files.length !== opened.files.length ||
    draft.files.some((f) => fileChanged(opened, f))
  );
}

/** Invisible formatting characters, the same ranges as `invisible` in `crates/core/src/content/format.rs`. */
const INVISIBLE =
  /[\u00ad\u0600-\u0605\u061c\u06dd\u070f\u0890\u0891\u08e2\u180e\u200b-\u200f\u202a-\u202e\u2060-\u2064\u2066-\u206f\ufeff\ufff9-\ufffb\u{110bd}\u{110cd}\u{13430}-\u{1343f}\u{1bca0}-\u{1bca3}\u{1d173}-\u{1d17a}\u{e0001}\u{e0020}-\u{e007f}]/u;

const same = (a: string, b: string) => a.normalize("NFC").toLowerCase() === b.normalize("NFC").toLowerCase();

/**
 * Why a name cannot be given to the file `id`, as an interface key, or null when it can.
 * Early help only: saving goes through the same rules in `core`, which decide.
 */
export function checkFileName(name: string, files: DraftFile[], id: number): Key | null {
  const n = name.normalize("NFC");
  if (n === "" || n.trim() !== n) return "code.nameEmpty";
  if ([...n].length > MAX_FILE_NAME) return "code.nameLong";
  if (/[/\\]/.test(n) || n === "." || n === "..") return "code.namePath";
  if (/[\p{Cc}\u2028\u2029]/u.test(n)) return "code.nameControl";
  if (INVISIBLE.test(n)) return "code.nameInvisible";
  if (files.some((f) => f.id !== id && same(f.name, n))) return "code.nameTaken";
  return null;
}
