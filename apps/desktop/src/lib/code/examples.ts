// The ready-made programs for the code editor. The text of each one is a plain file in
// `examples/<language>/<id>.<extension>` (with a `.out` sidecar that only the Rust test reads),
// loaded on demand as its own small chunk. Titles and descriptions are in the dictionaries.
import type { Key } from "../i18n/en";

export type ExampleLanguage = "lua" | "javascript";

export interface Example {
  language: ExampleLanguage;
  id: string;
  /** Dictionary keys, shown through `t(...)`. */
  title: Key;
  description: Key;
}

const IDS: Record<ExampleLanguage, readonly string[]> = {
  lua: [
    "values-types",
    "numbers-math-bitwise",
    "strings-patterns",
    "tables",
    "functions-varargs",
    "control-flow-goto",
    "metatables",
    "objects-inheritance",
    "coroutines",
    "errors-pcall",
    "close-const",
    "utf8-text",
  ],
  javascript: [
    "variables-types",
    "strings-templates",
    "functions-closures",
    "destructuring-operators",
    "control-flow-labels",
    "classes",
    "iterators-generators",
    "async-promises",
    "collections",
    "arrays-objects",
    "symbols-proxy-reflect",
    "bigint-typed-arrays",
    "regex",
    "json-date",
    "errors",
  ],
};

export const EXTENSION: Record<ExampleLanguage, string> = { lua: "lua", javascript: "js" };

/** Every example, in the order the picker shows them. */
export const EXAMPLES: readonly Example[] = (Object.keys(IDS) as ExampleLanguage[]).flatMap((language) =>
  IDS[language].map((id) => ({
    language,
    id,
    title: `example.${language}.${id}.title` as Key,
    description: `example.${language}.${id}.desc` as Key,
  })),
);

/** The examples of one language; any other value, such as a `.txt` file's no language, has none. */
export function examplesFor(language: string | null | undefined): Example[] {
  return EXAMPLES.filter((example) => example.language === language);
}

const files = import.meta.glob("./examples/*/*.{lua,js}", { query: "?raw", import: "default" }) as Record<
  string,
  () => Promise<string>
>;

/** Reads the text of an example. Rejects if the file cannot be loaded. */
export function loadExample(example: Pick<Example, "language" | "id">): Promise<string> {
  const load = files[`./examples/${example.language}/${example.id}.${EXTENSION[example.language]}`];
  return load ? load() : Promise.reject(new Error(`no example ${example.language}/${example.id}`));
}
