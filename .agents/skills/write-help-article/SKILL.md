---
name: write-help-article
description: Write or change a help article in the Atlas Learn app, in English, Portuguese and Spanish. Use when a change is visible to people using the app, when a plan has a docs(help) item, when asked to document a feature for users, or when a pull request needs its help article.
---

# Write a help article

The Help section is the documentation for people using the app. Technical material goes in `docs/`, never here. User help is Markdown articles in `apps/desktop/src/lib/help/`, in all three languages, with no internals and no links. Commit format is in `semantic-commit`.

## Where things are

| Piece | Path (in `apps/desktop/src/lib/`) |
| --- | --- |
| Articles | `help/<locale>/<slug>.md`, with `<locale>` one of `en`, `pt-BR`, `es` |
| The list, order and "see also" | `HELP` in `help/articles.ts` |
| Article titles | `help.<slug>.title` in `i18n/en.ts`, `pt-BR.ts` and `es.ts` |
| The screen | `help/Help.svelte` (screen texts go through `t(...)`) |
| The checks | `apps/desktop/tests/help/content.test.ts`, with the helpers in `content.ts` beside it |

## Write it

1. Write the English article first: one task per article, short, second person, plain words. What the person **sees**, then what to click. No internals: no table names, crates, commands, branch names, file formats.
2. Start with a `#` title. Use `##` headings, `-` lists and numbered steps.
3. **Bold is only for names shown in the interface**, written exactly as the dictionary of that language has them (`en.ts`, `pt-BR.ts`, `es.ts`). Never bold for emphasis. Labels with `{holes}` (for example the Drill button) are written without bold.
4. No links of any kind and no HTML: the renderer prints links as text. Point to another article with `seeAlso` in `HELP`, which the screen shows as buttons.
5. Original wording. Do not copy text from other projects or docs without checking its license (`AGENTS.md`).
6. `import-from-ai` follows `contract-sync`: a user-facing description only, no field lists, no prompt text. A person reviews it after every change.

## Translate it

- Translate to `pt-BR` and `es` keeping the same structure: the same number of headings, list items, code spans and bold labels (the test fails otherwise). A light-level agent (`model-levels`) may draft, using the glossary in the existing dictionaries. Keep the same wording for the same term, keep every step and every warning.
- Add the title key in all three dictionaries and an entry in `HELP`. New articles in a new language folder need the same slugs in every language.
- A person reads the first drafts of a new area once; later changes can be reviewed in the PR.

## Check

```sh
cd apps/desktop && pnpm check && pnpm test && pnpm build
```

Then look at the article in the running app in all three languages (`verify-ui`): Help in the sidebar, each article, a "see also" button.

Commit as `docs(help): <what>`, one article (or one change) per commit. If users notice, update `CHANGELOG.md`; tick `ROADMAP.md` when the guide set grows.
