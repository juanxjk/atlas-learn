// The last choices on the Import screen are a preference of this device, like the theme: they stay in the
// webview's storage, never in study data. The topic is not kept (topics belong to a profile and may be gone),
// and neither are the material (large, and it belongs to one import) and what kind it is (guessed from it).
import { DEFAULTS, DIFFICULTIES, LANGUAGES, SCOPES, STARTERS, type PromptForm } from "./promptOptions";

export const KEY = "atlas-learn.import-prompt";
const MAX_OTHER = 100;

const oneOf = <T extends string>(list: readonly T[], value: unknown, fallback: T): T =>
  list.find((item) => item === value) ?? fallback;

/** A stored value is trusted only field by field: anything unknown or oddly typed falls back to the default. */
export function parseChoices(raw: unknown): PromptForm {
  const stored = typeof raw === "object" && raw !== null ? (raw as Record<string, unknown>) : {};
  const quantity = stored.quantity;
  return {
    scope: oneOf(SCOPES, stored.scope, DEFAULTS.scope),
    material: "",
    kind: DEFAULTS.kind,
    language: oneOf(LANGUAGES, stored.language, DEFAULTS.language),
    other: typeof stored.other === "string" ? stored.other.slice(0, MAX_OTHER) : DEFAULTS.other,
    topic: null,
    quantity:
      typeof quantity === "number" && Number.isInteger(quantity) && quantity >= 1 && quantity <= 500 ? quantity : null,
    difficulty: oneOf(["", ...DIFFICULTIES] as const, stored.difficulty, DEFAULTS.difficulty),
    starters: oneOf(STARTERS, stored.starters, DEFAULTS.starters),
  };
}

export function storedChoices(): PromptForm {
  try {
    const text = localStorage.getItem(KEY);
    return parseChoices(text ? JSON.parse(text) : null);
  } catch {
    return { ...DEFAULTS };
  }
}

export function rememberChoices(form: PromptForm): void {
  try {
    const { topic: _topic, material: _material, kind: _kind, ...rest } = form;
    localStorage.setItem(KEY, JSON.stringify(rest));
  } catch {
    // Storage refused: the choices last until the window closes.
  }
}
