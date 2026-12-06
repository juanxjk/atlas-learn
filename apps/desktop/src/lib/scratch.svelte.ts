// The scratchpad's text, kept while the app is open. It is not saved to disk.
export type Language = "lua" | "javascript";

export const scratch = $state({
  language: "lua" as Language,
  source: {
    lua: 'for i = 1, 3 do\n    print("hello", i)\nend\n',
    javascript: 'for (let i = 1; i <= 3; i++) {\n    console.log("hello", i);\n}\n',
  } as Record<Language, string>,
});
