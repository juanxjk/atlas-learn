// The editable copy of a code item, and what to save from it. Names, sizes and
// counts are checked by the backend; the limit here only disables a button.
import type { CodeContent } from "./api";

export const MAX_FILES = 20;

/** `id` follows a file through renames; it is not saved. */
export type DraftFile = { id: number; name: string; content: string };
export type CodeDraft = { title: string; description: string; tags: string; files: DraftFile[] };

const empty: CodeContent = {
  type: "code",
  title: "",
  description: "",
  tags: [],
  files: [{ name: "untitled.txt", content: "" }],
};

export function toDraft(item: CodeContent = empty): CodeDraft {
  return {
    title: item.title,
    description: item.description,
    tags: item.tags.join(", "),
    files: item.files.map((file, id) => ({ id, ...file })),
  };
}

export function newFile(files: DraftFile[]): DraftFile {
  const taken = new Set(files.map((f) => f.name.toLowerCase()));
  let name = "untitled.txt";
  for (let n = 2; taken.has(name); n++) name = `untitled-${n}.txt`;
  return { id: Math.max(-1, ...files.map((f) => f.id)) + 1, name, content: "" };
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

/** `original` is what the editor opened, if it was not new. */
export function fromDraft(draft: CodeDraft, original?: CodeContent): CodeContent {
  // A stored tag may hold a comma, so untouched tags are not split again.
  const tags =
    original && draft.tags === original.tags.join(", ")
      ? [...original.tags]
      : draft.tags.split(",").map((t) => t.trim()).filter(Boolean);
  return {
    type: "code",
    tags,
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
    draft.tags !== opened.tags ||
    draft.files.length !== opened.files.length ||
    draft.files.some((f) => fileChanged(opened, f))
  );
}
