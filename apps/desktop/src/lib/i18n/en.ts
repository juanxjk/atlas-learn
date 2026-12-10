// English is the source of truth: the other languages must have exactly these keys.
// A key with a count has a `.one` and an `.other` form (`.many` only where a language needs it).
export const en = {
  "common.cancel": "Cancel",
  "common.save": "Save",
  "common.delete": "Delete",
  "language.label": "Language",
  "language.system": "System",
  "theme.label": "Color theme",
  "theme.system": "System",
  "theme.light": "Light",
  "theme.dark": "Dark",
  "theme.mono": "Black and white",
  "theme.developer": "Developer",
  "theme.colorful": "Colorful",
} as const;

export type Key = keyof typeof en;
