import { describe, expect, it } from "vitest";
import dialog from "$lib/profiles/GithubImportDialog.svelte?raw";
import screen from "$lib/profiles/ProfileScreen.svelte?raw";

describe("the GitHub import dialog", () => {
  it("shows what a repository says as text only", () => {
    expect(dialog).not.toContain("{@html");
    // name, description, repository and topics are interpolated, never rendered as markup
    for (const shown of ["{preview.name}", "{preview.description}", "{topic}"]) expect(dialog).toContain(shown);
    expect(dialog).not.toContain("<Markdown");
  });

  it("imports only what was previewed, by its token", () => {
    expect(dialog).toContain("githubImport(preview.token)");
    expect(dialog).not.toMatch(/githubImport\((?!preview\.token)/);
  });

  it("drops the preview when it is closed without importing", () => {
    expect(dialog).toContain("githubCancel()");
    expect(dialog).toMatch(/onclose=\{leave\}/);
  });

  it("is opened from the Profiles screen", () => {
    expect(screen).toContain("<GithubImportDialog");
    expect(screen).toContain('t("profile.importGithub")');
  });
});

describe("sharing a profile as a study", () => {
  it("asks the system for the folder and shows the result as text", () => {
    expect(screen).toContain("exportStudy(t(");
    expect(screen).toContain('t("profile.exportStudy")');
    expect(screen).not.toContain("{@html");
  });
});
