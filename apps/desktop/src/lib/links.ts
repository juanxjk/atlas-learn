/** Shown as text. Opening one goes by its name: Rust holds the address it opens. */
export const LINKS = {
  author: "https://github.com/juanxjk",
  repository: "https://github.com/juanxjk/atlas-learn",
} as const;

export type LinkName = keyof typeof LINKS;
