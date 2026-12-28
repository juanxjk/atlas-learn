// A few rules that find bugs. Style is Prettier's job, and unused code is the type check's.
import svelte from "eslint-plugin-svelte";
import ts from "typescript-eslint";

export default ts.config(
  { ignores: ["dist/", "coverage/", "src-tauri/", "public/", "src/lib/examples/"] },
  // Registers the plugins and the parser for Svelte files; no preset rules are turned on by these two.
  ...svelte.configs.base,
  { plugins: { "@typescript-eslint": ts.plugin } },
  {
    files: ["**/*.{js,mjs,ts,svelte}"],
    linterOptions: { reportUnusedDisableDirectives: "error" },
    rules: {
      "no-constant-binary-expression": "error",
      "no-constant-condition": "error",
      "no-self-compare": "error",
      "no-unsafe-finally": "error",
      "no-unsafe-optional-chaining": "error",
      "no-loss-of-precision": "error",
    },
  },
  { files: ["**/*.ts"], languageOptions: { parser: ts.parser } },
  { files: ["**/*.svelte"], languageOptions: { parserOptions: { parser: ts.parser } } },
  {
    // The rules that need types.
    files: ["**/*.{ts,svelte}"],
    languageOptions: {
      parserOptions: {
        projectService: { allowDefaultProject: ["vite*.ts"] },
        tsconfigRootDir: import.meta.dirname,
        extraFileExtensions: [".svelte"],
      },
    },
    rules: {
      "@typescript-eslint/await-thenable": "error",
      // `unmount` returns a promise that only tracks the leaving transitions.
      "@typescript-eslint/no-floating-promises": [
        "error",
        { allowForKnownSafeCalls: [{ from: "package", name: "unmount", package: "svelte" }] },
      ],
      "@typescript-eslint/no-for-in-array": "error",
      "@typescript-eslint/no-misused-promises": "error",
    },
  },
  {
    files: ["**/*.svelte"],
    rules: {
      "svelte/infinite-reactive-loop": "error",
      "svelte/no-at-html-tags": "error",
      "svelte/no-dom-manipulating": "error",
      "svelte/no-dupe-else-if-blocks": "error",
      "svelte/no-dupe-style-properties": "error",
      "svelte/no-not-function-handler": "error",
      "svelte/no-object-in-text-mustaches": "error",
      "svelte/no-unknown-style-directive-property": "error",
    },
  },
);
