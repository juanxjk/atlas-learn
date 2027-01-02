// Reading the file chosen on the Import screen. It is checked before it is read and decoded strictly, so a
// file that is not UTF-8 is refused instead of being imported with replaced characters.
import type { Key } from "../i18n/en";

/** The same limit as `MAX_PAYLOAD_BYTES` in `crates/core/src/content/format.rs`. */
export const MAX_IMPORT_BYTES = 5_000_000;

export async function readImportFile(file: File): Promise<{ text: string } | { problem: Key }> {
  if (file.size > MAX_IMPORT_BYTES) return { problem: "import.fileTooBig" };
  try {
    const bytes = await file.arrayBuffer();
    try {
      return { text: new TextDecoder("utf-8", { fatal: true }).decode(bytes) };
    } catch {
      return { problem: "import.fileNotText" };
    }
  } catch {
    return { problem: "import.fileFailed" };
  }
}
