// Errors arrive with a `code`; the interface writes them in its own language. The English `message`
// from the core is shown for a code that is not listed here (for example `rejected`).
import { t } from "./i18n.svelte";
import type { Key } from "./i18n/en";

/** Codes sent by `Error::code` in `crates/core/src/lib.rs`, and by the app itself, that have a text. */
export const TRANSLATED: Record<string, Key> = {
  invalid_format: "error.invalid_format",
  missing_topic: "error.missing_topic",
  existing_keys: "error.existing_keys",
  file: "error.file",
  database: "error.database",
  unreadable_data: "error.unreadable_data",
  scheduling: "error.scheduling",
  open_data: "error.open_data",
  browser: "error.browser",
  script_busy: "error.script_busy",
  runner_failed: "error.runner_failed",
};

type Raw = { message: string; details?: string[]; code?: unknown; params?: unknown };

/** The message in the active language, or the English one if the code is unknown. */
export function messageOf(raw: Raw): string {
  const key = typeof raw.code === "string" ? Object.hasOwn(TRANSLATED, raw.code) && TRANSLATED[raw.code] : false;
  if (!key) return raw.message;
  const params: Record<string, string> = {};
  if (typeof raw.params === "object" && raw.params !== null) {
    for (const [name, value] of Object.entries(raw.params)) if (typeof value === "string") params[name] = value;
  }
  return t(key, params);
}
