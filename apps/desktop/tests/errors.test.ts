import { afterEach, describe, expect, it } from "vitest";
import archive from "../../../../crates/github/src/archive.rs?raw";
import folder from "../../../../crates/github/src/folder.rs?raw";
import download from "../../../../crates/github/src/download.rs?raw";
import link from "../../../../crates/github/src/link.rs?raw";
import rust from "../../../../crates/core/src/lib.rs?raw";
import tauri from "../../src-tauri/src/github.rs?raw";
import videoFetch from "../../../../crates/video/src/fetch.rs?raw";
import videoLink from "../../../../crates/video/src/link.rs?raw";
import videoTauri from "../../src-tauri/src/video.rs?raw";
import { failure } from "./api";
import { TRANSLATED, warningText } from "./errors";
import { setLocale } from "./i18n.svelte";

afterEach(() => setLocale("en"));

describe("highlight note errors", () => {
  // Every refusal of highlight_notes.rs, with its numbers filled in as the core writes them.
  const messages = [
    "at most 500 highlight notes can be changed at once",
    "item 7 does not exist or is not a note",
    "a highlight id must have 4 to 16 lowercase letters or digits",
    "a highlight note must be on one line",
    "a highlight note cannot contain control or invisible characters",
    "a highlight note has at most 500 characters",
    "a note can keep at most 2000 highlight notes",
    "unknown learning status",
    "at most 500 cards can be made at once",
    "that highlight is not in this note",
    "the key of that card is taken by another item",
    "that highlight is in this note more than once; edit the note and save it again",
  ];

  it("are written in each language, with their numbers", () => {
    for (const locale of ["en", "pt-BR", "es"] as const) {
      setLocale(locale);
      for (const message of messages) {
        const shown = failure({ message, code: "rejected", params: {} }).message;
        expect(shown, `${locale}: ${message}`).not.toBe(message);
        expect(shown).not.toContain("{");
      }
    }
  });

  it("match the refusals in the core source", async () => {
    const source =
      (await import("../../../../crates/core/src/highlight_notes.rs?raw")).default +
      (await import("../../../../crates/core/src/highlight_cards.rs?raw")).default +
      (await import("../../../../crates/core/src/seed.rs?raw")).default;
    const written = [...source.matchAll(/Error::Rejected\(\s*(?:format!\(\s*)?"([^"]+)"/g)].map((m) => m[1]);
    expect(written.length).toBeGreaterThanOrEqual(messages.length);
    for (const text of written) {
      const filled = text.replace(/\{MAX_[A-Z_]+\}/g, "5").replace(/\{id\}/g, "7");
      const shown = failure({ message: filled, code: "rejected" }).message;
      expect(shown, text).not.toBe(filled);
    }
  });
});

describe("a drawing file with a reserved field name", () => {
  it("is explained in each language", () => {
    const message = "this file has a reserved field name";
    for (const locale of ["en", "pt-BR", "es"] as const) {
      setLocale(locale);
      expect(failure({ message, code: "rejected" }).message, locale).not.toBe(message);
    }
  });
});

describe("data of a newer version", () => {
  it("is refused in each language", () => {
    for (const locale of ["en", "pt-BR", "es"] as const) {
      setLocale(locale);
      for (const raw of [
        { message: "x", code: "newer_format", params: { version: "2" } },
        { message: "this study was made by a newer version of Atlas Learn", code: "rejected" },
      ]) {
        const shown = failure(raw).message;
        expect(shown, locale).not.toBe(raw.message);
        expect(shown).not.toContain("{");
      }
    }
  });

  it("is named in the reader's language when the data cannot be opened at start", () => {
    setLocale("es");
    const reason = "the list of profiles was written by a newer version of the app";
    const shown = failure({ message: "x", code: "open_data", params: { reason } }).message;
    expect(shown).toContain("versión más nueva");
    expect(shown).not.toContain(reason);
  });
});

describe("example challenge errors", () => {
  it("are written in each language", () => {
    for (const locale of ["en", "pt-BR", "es"] as const) {
      setLocale(locale);
      for (const message of [
        "more keys were sent than there are example challenges",
        "one of the chosen challenges is not an example of this app",
      ]) {
        const shown = failure({ message, code: "rejected" }).message;
        expect(shown, `${locale}: ${message}`).not.toBe(message);
        expect(shown).not.toContain("{");
      }
    }
  });
});

describe("video note errors", () => {
  it("writes every code of the video crate and the app in the three languages", () => {
    const sent = [videoFetch, videoLink].flatMap((source) =>
      [...source.matchAll(/=> "(video_[a-z_]+)",/g)].map((m) => m[1]),
    );
    sent.push(...[...videoTauri.matchAll(/(?:fail|coded)\(\s*"(video_[a-z_]+)"/g)].map((m) => m[1]));
    expect(sent.length).toBeGreaterThanOrEqual(19);
    expect(sent).toContain("video_busy");
    for (const code of sent) {
      expect(code in TRANSLATED, code).toBe(true);
      for (const locale of ["en", "pt-BR", "es"] as const) {
        setLocale(locale);
        const shown = failure({ message: "English fallback", code, params: {} }).message;
        expect(shown, `${code} ${locale}`).not.toBe("English fallback");
      }
    }
  });

  it("writes every refusal of the video notes in the three languages", async () => {
    const source = (await import("../../../../crates/core/src/video_notes.rs?raw")).default;
    const written = [...source.matchAll(/Error::Rejected\(\s*(?:format!\(\s*)?"([^"]+)"/g)].map((m) => m[1]);
    written.push("this note has no video");
    expect(written.length).toBeGreaterThanOrEqual(12);
    for (const text of written) {
      const filled = text.replace(/\{MAX_[A-Z_]+\}/g, "5");
      for (const locale of ["en", "pt-BR", "es"] as const) {
        setLocale(locale);
        const shown = failure({ message: filled, code: "rejected" }).message;
        // Refusals made only for other things (a note id) are matched elsewhere.
        if (/^item \{id\}/.test(filled)) continue;
        expect(shown, `${locale}: ${text}`).not.toBe(filled);
        expect(shown).not.toMatch(/\{\w+\}/);
      }
    }
  });
});

describe("translated errors", () => {
  it("writes a known code in the active language, with its values", () => {
    const e = {
      message: "topic does not exist: math",
      details: ["maths"],
      code: "missing_topic",
      params: { path: "math" },
    };
    expect(failure(e).message).toBe("Topic does not exist: math");
    setLocale("pt-BR");
    expect(failure(e)).toMatchObject({ message: "O tópico não existe: math", details: ["maths"] });
  });

  it("shows the English message for a code it does not know, or none", () => {
    setLocale("es");
    expect(failure({ message: "something new went wrong", code: "rejected", params: {} }).message).toBe(
      "something new went wrong",
    );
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

  it("writes the refusals about code items in every language", () => {
    const refusals = [
      "this code item no longer exists",
      "this code item changed since you opened it; copy your text and open it again",
      "only cards, questions and code can be saved here",
    ];
    for (const locale of ["pt-BR", "es"] as const) {
      setLocale(locale);
      for (const message of refusals) expect(failure({ message, code: "rejected" }).message).not.toBe(message);
    }
    setLocale("en");
    expect(failure({ message: refusals[2], code: "rejected" }).message).toBe(
      "Only cards, questions and code can be saved here.",
    );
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
    expect(failure({ message: "x", code: "file", params: { detail: { evil: 1 } } }).message).toBe(
      "File error: {detail}",
    );
  });

  it("lists every code the core can send", () => {
    const sent = [...rust.matchAll(/=> "([a-z_]+)",/g)].map((m) => m[1]);
    expect(sent.length).toBeGreaterThanOrEqual(8);
    // `rejected` carries free English text, so it is shown as it comes.
    expect(sent.filter((code) => code !== "rejected" && !(code in TRANSLATED))).toEqual([]);
  });

  it("writes every code of the GitHub import in the three languages, with its values", () => {
    const sent = [archive, download, folder, link].flatMap((source) =>
      [...source.matchAll(/=> "([a-z_]+)",/g)].map((m) => m[1]),
    );
    expect(sent.length).toBeGreaterThanOrEqual(25);
    sent.push(...[...tauri.matchAll(/code: "([a-z_]+)",/g)].map((m) => m[1]));
    expect(sent).toContain("preview_gone");
    for (const code of sent) {
      expect(code in TRANSLATED, code).toBe(true);
      for (const locale of ["en", "pt-BR", "es"] as const) {
        setLocale(locale);
        const message = failure({
          message: "English fallback",
          code,
          params: { path: "content/a.json", field: "name" },
        }).message;
        expect(message, `${code} ${locale}`).not.toBe("English fallback");
        expect(message, `${code} ${locale}`).not.toMatch(/\{\w+\}/);
      }
    }
    setLocale("en");
    expect(failure({ message: "x", code: "archive_unsafe_entry", params: { path: "a/b.json" } }).message).toContain(
      "a/b.json",
    );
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
    const files =
      "Files made by a development version from before the first release were left where they are and not imported.";
    expect(warningText(files)).not.toBe(files);
    const refused =
      "this profile was made by a development version from before the first release, so it cannot be opened; its files were left as they are";
    expect(failure({ message: refused, code: "rejected" }).message).not.toBe(refused);
  });
});

describe("backup errors", () => {
  it("writes every refusal of backing up and restoring in the three languages", async () => {
    const sources = await Promise.all([
      import("../../../../crates/core/src/backup.rs?raw"),
      import("../../../../crates/core/src/restore.rs?raw"),
      import("../../../../crates/core/src/schema_check.rs?raw"),
      import("../../../../crates/archive/src/pack.rs?raw"),
      import("../../../../crates/archive/src/unpack.rs?raw"),
    ]);
    const written = sources.flatMap((source) =>
      [
        ...source.default
          .split("#[cfg(test)]\nmod")[0]
          .matchAll(/(?:rejected|Rejected)\(\s*(?:format!\(\s*)?"((?:[^"\\]|\\.)*)"/g),
      ].map((m) => m[1]),
    );
    expect(written.length).toBeGreaterThanOrEqual(30);
    for (const text of written) {
      const filled = text.replace(/\\"/g, '"').replace(/\{[A-Za-z_]*\}/g, "5");
      for (const locale of ["en", "pt-BR", "es"] as const) {
        setLocale(locale);
        const shown = failure({ message: filled, code: "rejected" }).message;
        expect(shown, `${locale}: ${text}`).not.toBe(filled);
        expect(shown).not.toMatch(/\{\w+\}/);
      }
    }
  });
});

// The Rust code a refusal can come from. The MCP server writes its own answers, for an agent.
const rustFiles = import.meta.glob(
  ["../../../../crates/{core,archive,github}/src/**/*.rs", "../../src-tauri/src/**/*.rs", "!**/*_tests.rs"],
  { query: "?raw", import: "default", eager: true },
) as Record<string, string>;

/** The texts inside each `Rejected(...)`, `rejected(...)` and `fail("rejected", ...)`, whatever is around them. */
function refusals(source: string): string[] {
  const found: string[] = [];
  for (const call of source.split("#[cfg(test)]\nmod")[0].matchAll(/\b(?:[Rr]ejected|fail)\(/g)) {
    const texts: string[] = [];
    let depth = 1;
    for (const [part, text] of source.slice(call.index + call[0].length).matchAll(/"((?:[^"\\]|\\.)*)"|[()]/gs)) {
      if (part === "(") depth += 1;
      else if (part === ")") depth -= 1;
      else texts.push(text.replace(/\\"/g, '"'));
      if (depth === 0) break;
    }
    if (call[0] !== "fail(") found.push(...texts);
    else if (texts[0] === "rejected") found.push(...texts.slice(1));
  }
  return found;
}

/** Said only to an agent or a developer, never in the interface. */
const NEVER_SHOWN = [
  // `Db::open_shared`, `check_integrity` and `Profiles::resolve_shared`: the MCP server's own way in.
  "this profile is not set up yet; open it once in Atlas Learn",
  "this profile's database file is empty; in Atlas Learn, restore a backup of this profile",
  "this profile was moved to another folder; start this program again",
  "this profile was written by a newer version of the app (schema version {version}); update this program to match the app",
  "the profile database is damaged",
  "open Atlas Learn once first, so it can set up your profiles",
  "the list of profiles was written by a different version of Atlas Learn",
  "no profile has that id",
  "the profile's folder holds no profile",
  // `agent.rs`: the searches of an agent.
  "the search must be 1 to {MAX_QUERY} characters, with no control characters",
  "that topic does not exist",
  // `db::snapshot`, which only tests call until there is a migration.
  "the database file has no usable name",
  "the backups folder is not a folder",
  "this backup already exists",
  "the backup path is not valid text",
  // A drawing has a text of its own here, so this one is never put together.
  "this drawing changed since you opened it; copy your text and open it again",
  // A mistake in the app's own code.
  "an import cannot use the source of the user's own edits",
];

describe("every refusal in the Rust code", () => {
  const written = [...new Set(Object.values(rustFiles).flatMap(refusals))];

  it("is written in the three languages, unless only an agent reads it", () => {
    expect(written.length).toBeGreaterThanOrEqual(130);
    const missing = written
      .flatMap((text) =>
        text.includes("{noun}")
          ? ["note", "card", "question", "drawing", "code item"].map((noun) => text.replace("{noun}", noun))
          : [text],
      )
      .filter((text) => !NEVER_SHOWN.includes(text))
      .map((text) => text.replace(/\{\w*\}/g, "5"))
      .filter((message) =>
        (["en", "pt-BR", "es"] as const).some((locale) => {
          setLocale(locale);
          const shown = failure({ message, code: "rejected" }).message;
          return shown === message || /\{\w+\}/.test(shown);
        }),
      );
    expect(missing).toEqual([]);
  });

  it("lists no exception that is gone from the code", () => {
    const known = written.map((text) => text.replace("{noun}", "drawing"));
    expect(NEVER_SHOWN.filter((text) => !known.includes(text))).toEqual([]);
  });

  it("names the key that clashes", () => {
    setLocale("es");
    expect(
      failure({ message: 'key "k-1" belongs to a card and cannot become a multiple_choice', code: "rejected" }).message,
    ).toContain('"k-1"');
  });
});

describe("the few things a person is told about a video", () => {
  it("merges the backend's codes into messages that say what to do", () => {
    setLocale("en");
    const say = (code: string) => failure({ message: "x", code, params: {} }).message;
    for (const code of ["video_offline", "video_timeout", "video_insecure"])
      expect(say(code)).toBe("Couldn't reach the video site. Check your internet connection and try again.");
    for (const code of [
      "not_found",
      "unavailable",
      "restricted",
      "no_captions",
      "malformed",
      "too_large",
      "too_long",
      "rate_limited",
    ])
      expect(say(`video_${code}`), code).toBe(
        "Couldn't get a transcript for this video. YouTube may not have one, or you may be offline.",
      );
    for (const code of ["empty", "not_youtube", "playlist", "bad_id"])
      expect(say(`video_link_${code}`)).toBe("This isn't a link to a YouTube video.");
    for (const message of [
      "a transcript cannot contain control characters",
      "a transcript has at most 20000 lines",
      "a transcript has at most 1000000 characters",
      "a caption has a time that cannot be read",
    ]) {
      expect(failure({ message, code: "rejected" }).message, message).toBe(
        "Couldn't get a transcript for this video. YouTube may not have one, or you may be offline.",
      );
    }
  });
});
