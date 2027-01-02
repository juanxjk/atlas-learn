// What the Import screen's form sends to `import_prompt`, kept apart from the component so it can be tested.
import type { PromptLanguage, PromptOptions, PromptScope } from "../api";

export const SCOPES: readonly PromptScope[] = ["all", "notes", "cards", "multiple_choice", "challenges", "code"];
export const DIFFICULTIES = ["easy", "medium", "hard"] as const;
export const STARTERS = ["both", "lua", "javascript"] as const;
/** "same" follows the material the user gives the AI; "other" uses the typed name. */
export const LANGUAGES = ["same", "en", "pt-BR", "es", "other"] as const;

export type PromptForm = {
  scope: PromptScope;
  /** The text, notes or subject the AI turns into content. Never remembered. */
  material: string;
  /** A text to study from, or a subject for the AI to cover. Guessed from the material until chosen. */
  kind: "text" | "subject";
  language: (typeof LANGUAGES)[number];
  other: string;
  /** The names of the chosen topic, or null for none. */
  topic: string[] | null;
  quantity: number | null;
  difficulty: (typeof DIFFICULTIES)[number] | "";
  starters: (typeof STARTERS)[number];
};

export const DEFAULTS: PromptForm = {
  scope: "all",
  material: "",
  kind: "subject",
  language: "same",
  other: "",
  topic: null,
  quantity: null,
  difficulty: "",
  starters: "both",
};

function language(form: PromptForm): PromptLanguage | null {
  if (form.language === "same") return null;
  if (form.language === "other") return form.other.trim() ? { other: form.other } : null;
  return { preset: form.language };
}

/** The command's options. A choice that does not apply to the scope is left out, so it never causes an error. */
export function toOptions(form: PromptForm): PromptOptions {
  const quantity = form.quantity;
  return {
    scope: form.scope,
    material: form.material,
    kind: form.kind,
    language: language(form),
    topic: form.topic && form.topic.length > 0 ? form.topic : null,
    // Out-of-range numbers are sent on: the core refuses them with a message.
    quantity:
      quantity === null || !Number.isFinite(quantity) ? null : Math.min(Math.max(0, Math.trunc(quantity)), 1_000_000),
    difficulty: form.difficulty || null,
    starters: form.scope === "challenges" && form.starters !== "both" ? form.starters : null,
  };
}

/** A short single line is a subject ("biology"); anything longer or on several lines is a text to study from. */
export const guessKind = (material: string): PromptForm["kind"] => {
  const text = material.trim();
  return text.length <= 120 && !text.includes("\n") ? "subject" : "text";
};
