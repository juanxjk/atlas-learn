// The Help section: Markdown articles for people using the app, one folder per language.
// The articles are content, bundled at build time. They hold no links: "see also" is a list of slugs shown as buttons.
import type { Locale } from "../locale";

export type HelpEntry = { slug: string; seeAlso: string[] };

/** The articles, in the order the reader sees them. Each slug needs a file in every language and a `help.<slug>.title` key. */
export const HELP: HelpEntry[] = [
  { slug: "getting-started", seeAlso: ["import-from-ai", "organize-topics", "study-and-drill", "settings"] },
  { slug: "organize-topics", seeAlso: ["getting-started", "trash"] },
  { slug: "trash", seeAlso: ["organize-topics", "profiles-and-data"] },
  { slug: "write-notes", seeAlso: ["study-and-drill", "highlights", "trash"] },
  { slug: "highlights", seeAlso: ["write-notes", "study-and-drill"] },
  { slug: "video-notes", seeAlso: ["write-notes", "highlights"] },
  { slug: "drawings", seeAlso: ["write-notes", "organize-topics"] },
  { slug: "code-editor", seeAlso: ["write-notes", "coding-challenges"] },
  { slug: "coding-challenges", seeAlso: ["code-editor", "study-and-drill"] },
  { slug: "import-from-ai", seeAlso: ["profiles-and-data", "import-from-github"] },
  { slug: "import-from-github", seeAlso: ["profiles-and-data", "import-from-ai"] },
  { slug: "study-and-drill", seeAlso: ["exams", "coding-challenges"] },
  { slug: "exams", seeAlso: ["study-and-drill"] },
  { slug: "connect-an-agent", seeAlso: ["import-from-ai", "profiles-and-data"] },
  { slug: "profiles-and-data", seeAlso: ["video-notes", "import-from-github", "settings"] },
  { slug: "settings", seeAlso: ["profiles-and-data", "connect-an-agent"] },
];

/** Every article file, keyed by `./<language>/<slug>.md`. */
export const FILES = import.meta.glob("./*/*.md", { query: "?raw", import: "default", eager: true }) as Record<
  string,
  string
>;

/** The article in the reader's language, or the English one when that language lacks it. Null when neither exists. */
export function article(files: Record<string, string>, slug: string, locale: Locale): string | null {
  return files[`./${locale}/${slug}.md`] ?? files[`./en/${slug}.md`] ?? null;
}

/** The dictionary key of an article title. */
export const titleKey = (slug: string) => `help.${slug}.title`;
