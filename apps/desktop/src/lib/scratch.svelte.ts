// The scratchpad's text, kept while the app is open. It is not saved to disk.
export type Language = "lua" | "javascript";

/** The text each language starts with. Replacing it with an example asks nothing. */
export const STARTER: Record<Language, string> = {
  lua: 'for i = 1, 3 do\n    print("hello", i)\nend\n',
  javascript: 'for (let i = 1; i <= 3; i++) {\n    console.log("hello", i);\n}\n',
};

export const scratch = $state({
  language: "lua" as Language,
  source: { ...STARTER } as Record<Language, string>,
  /** The last text put there that can be had again: an example, a note's code or what was saved. */
  clean: { ...STARTER } as Record<Language, string>,
});
