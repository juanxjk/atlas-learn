import { afterEach, describe, expect, it } from "vitest";
import archive from "../../../../crates/github/src/archive.rs?raw";
import folder from "../../../../crates/github/src/folder.rs?raw";
import download from "../../../../crates/github/src/download.rs?raw";
import link from "../../../../crates/github/src/link.rs?raw";
import rust from "../../../../crates/core/src/lib.rs?raw";
import tauri from "../../src-tauri/src/github.rs?raw";
import { failure } from "./api";
import { TRANSLATED, warningText } from "./errors";
import { setLocale } from "./i18n.svelte";

afterEach(() => setLocale("en"));

describe("translated errors", () => {
  it("writes a known code in the active language, with its values", () => {
    const e = { message: "topic does not exist: math", details: ["maths"], code: "missing_topic", params: { path: "math" } };
    expect(failure(e).message).toBe("Topic does not exist: math");
    setLocale("pt-BR");
    expect(failure(e)).toMatchObject({ message: "O tópico não existe: math", details: ["maths"] });
  });

  it("shows the English message for a code it does not know, or none", () => {
    setLocale("es");
    expect(failure({ message: "something new went wrong", code: "rejected", params: {} }).message).toBe("something new went wrong");
    expect(failure({ message: "boom", code: "invented" }).message).toBe("boom");
    expect(failure({ message: "plain" }).message).toBe("plain");
    expect(failure({ message: "toString", code: "toString" }).message).toBe("toString");
  });

  it("writes a refused action in the active language, with its values", () => {
    const e = { message: 'a topic named "Math" is already there; merge them instead', code: "rejected", params: {} };
    expect(failure(e).message).toBe('A topic named "Math" is already there. Merge them instead.');
    setLocale("pt-BR");
    expect(failure(e).message).toContain("Math");
    expect(failure(e).message).not.toBe('A topic named "Math" is already there. Merge them instead.');
    setLocale("es");
    expect(failure({ message: "no such exam", code: "rejected" }).message).not.toBe("no such exam");
  });

  it("tells a reply that is not JSON where it went wrong, in every language", () => {
    const params = { line: "2", column: "17" };
    for (const code of ["not_json", "not_json_chat"]) {
      for (const locale of ["en", "pt-BR", "es"] as const) {
        setLocale(locale);
        const message = failure({ message: "x", code, params }).message;
        expect(message).toContain("2");
        expect(message).toContain("17");
        expect(message).not.toContain("{line}");
        expect(message).not.toContain("{column}");
      }
    }
    setLocale("en");
    expect(failure({ message: "x", code: "not_json_chat", params }).message).toContain("Copy button");
  });

  it("ignores a parameter that is not text", () => {
    expect(failure({ message: "x", code: "file", params: { detail: { evil: 1 } } }).message).toBe("File error: {detail}");
  });

  it("lists every code the core can send", () => {
    const sent = [...rust.matchAll(/=> "([a-z_]+)",/g)].map((m) => m[1]);
    expect(sent.length).toBeGreaterThanOrEqual(8);
    // `rejected` carries free English text, so it is shown as it comes.
    expect(sent.filter((code) => code !== "rejected" && !(code in TRANSLATED))).toEqual([]);
  });

  it("writes every code of the GitHub import in the three languages, with its values", () => {
    const sent = [archive, download, folder, link].flatMap((source) => [...source.matchAll(/=> "([a-z_]+)",/g)].map((m) => m[1]));
    expect(sent.length).toBeGreaterThanOrEqual(25);
    sent.push(...[...tauri.matchAll(/code: "([a-z_]+)",/g)].map((m) => m[1]));
    expect(sent).toContain("preview_gone");
    for (const code of sent) {
      expect(code in TRANSLATED, code).toBe(true);
      for (const locale of ["en", "pt-BR", "es"] as const) {
        setLocale(locale);
        const message = failure({ message: "English fallback", code, params: { path: "content/a.json", field: "name" } }).message;
        expect(message, `${code} ${locale}`).not.toBe("English fallback");
        expect(message, `${code} ${locale}`).not.toMatch(/\{\w+\}/);
      }
    }
    setLocale("en");
    expect(failure({ message: "x", code: "archive_unsafe_entry", params: { path: "a/b.json" } }).message).toContain("a/b.json");
    expect(failure({ message: "x", code: "archive_manifest", params: { field: "name" } }).message).toContain("(name)");
  });

  it("writes the start-up warning of the profile list in the active language", () => {
    setLocale("pt-BR");
    const open = warningText('Could not open the profile "Ana": the file of this profile is missing');
    expect(open).toContain("Ana");
    expect(open).not.toContain("Could not open");
    expect(open).not.toContain("the file of this profile");
    expect(warningText("something unknown")).toBe("something unknown");
    setLocale("es");
    expect(warningText("These profiles could not be moved into their own folders and are not listed: \"Bo\" (x). Their files are where they were.")).toContain("Bo");
  });
});
