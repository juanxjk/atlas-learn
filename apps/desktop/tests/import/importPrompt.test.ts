import { describe, expect, it } from "vitest";
import screen from "$lib/import/ImportPrompt.svelte?raw";

// The text typed for the AI (a language, a topic) is untrusted markup if it ever reaches the page as HTML.
describe("the import prompt screen", () => {
  it("shows the preview and the typed language only as text", () => {
    expect(screen).not.toContain("{@html");
    expect(screen).toContain("{preview}</pre>");
    expect(screen).not.toMatch(/innerHTML/);
  });
});
