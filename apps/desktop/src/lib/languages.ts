// The languages offered for new code blocks.
import { LanguageDescription } from "@codemirror/language";
import { languages } from "@codemirror/language-data";

/** The word written after the opening fence. It must lead back to the same language. */
function fenceTag(language: LanguageDescription): string | undefined {
  return [language.name.toLowerCase(), ...language.alias].find(
    (tag) => !/\s/.test(tag) && LanguageDescription.matchLanguageName(languages, tag, false) === language,
  );
}

export const codeLanguages: { name: string; tag: string }[] = languages
  .flatMap((language) => {
    const tag = fenceTag(language);
    return tag ? [{ name: language.name, tag }] : [];
  })
  .sort((a, b) => a.name.localeCompare(b.name));
