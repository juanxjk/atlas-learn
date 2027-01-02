import { Text } from "@codemirror/state";
import { describe, expect, it } from "vitest";
import type { CodeContent } from "$lib/api";
import {
  checkFileName,
  draftChanged,
  fileChanged,
  fromDraft,
  lineBreak,
  newFile,
  runLanguage,
  setFirstLanguage,
  toDraft,
} from "$lib/code/codeDraft";

const stored: CodeContent = {
  type: "code",
  title: "A stack",
  description: "",
  tags: ["a, b"],
  files: [
    { name: "stack.lua", content: "return {}\r\n" },
    { name: "empty", content: "" },
  ],
};

describe("code drafts", () => {
  it("saves an untouched item exactly as it was", () => {
    expect(fromDraft(toDraft(stored))).toStrictEqual(stored);
  });

  it("keeps file identity out of what is saved and copies the tags", () => {
    const draft = toDraft();
    draft.tags = ["x", "y"];
    expect(fromDraft(draft)).toStrictEqual({
      type: "code",
      title: "",
      description: "",
      tags: ["x", "y"],
      files: [{ name: "main.lua", content: "" }],
    });
  });

  it("gives an added file its own id and a name not yet used", () => {
    const { files } = toDraft(stored);
    expect(newFile(files)).toEqual({ id: 2, name: "untitled.lua", content: "" });
    files[0].name = "UNTITLED.lua";
    files[1].name = "untitled-2.lua";
    expect(newFile(files).name).toBe("untitled-3.lua");
    expect(newFile([]).id).toBe(0);
  });

  it("names a new file after the extension of the first, or .txt when there is none", () => {
    for (const first of ["Makefile", ".env", "main.", "a.b c"]) {
      expect(newFile([{ id: 0, name: first, content: "" }]).name).toBe("untitled.txt");
    }
    const long = `x.${"e".repeat(98)}`;
    expect(newFile([{ id: 0, name: long, content: "" }]).name).toBe("untitled.txt");
    const fits = `x.${"e".repeat(79)}`;
    expect([...newFile([{ id: 0, name: fits, content: "" }]).name].length).toBeLessThanOrEqual(100);
  });

  it("starts as main.lua and is not changed by going to JavaScript and back", () => {
    const draft = toDraft();
    const opened = toDraft();
    expect(draft.files[0].name).toBe("main.lua");
    setFirstLanguage(draft.files, "javascript");
    expect(draft.files[0].name).toBe("main.js");
    expect(draftChanged(opened, draft)).toBe(true);
    setFirstLanguage(draft.files, "lua");
    expect(draftChanged(opened, draft)).toBe(false);
  });

  it("gives the first file another name when its language name is taken", () => {
    const { files } = toDraft();
    files.push({ id: 1, name: "Main.JS", content: "" });
    setFirstLanguage(files, "javascript");
    expect(files.map((f) => f.name)).toEqual(["main-2.js", "Main.JS"]);
    setFirstLanguage(files, "lua");
    expect(files[0].name).toBe("main.lua");
  });
});

describe("runLanguage", () => {
  it("knows the files the runner can run", () => {
    expect(runLanguage("main.lua")).toBe("lua");
    expect(runLanguage("MAIN.LUA")).toBe("lua");
    expect(runLanguage("ملف.lua")).toBe("lua");
    for (const name of ["a.js", "a.mjs", "a.cjs", "A.JS"]) expect(runLanguage(name)).toBe("javascript");
  });

  it("does not guess for any other name", () => {
    const names = [
      "a.jsx",
      "a.ts",
      "a.py",
      "main.lua.",
      "main\uFF0Elua",
      "main.lua\u200B",
      ".lua",
      "lua",
      "",
      "a.lua ",
    ];
    for (const name of names) expect(runLanguage(name), JSON.stringify(name)).toBeNull();
  });

  it("goes by the real extension of a name with a direction override", () => {
    expect(runLanguage("main\u202Eaul.js")).toBe("javascript");
  });
});

describe("line breaks", () => {
  it("are saved as the opened file had them", () => {
    for (const text of ["a\r\nb\r\n", "a\nb\n", ""]) {
      // The editor splits a text into lines like this.
      const doc = Text.of(text.split(/\r\n?|\n/));
      expect(doc.sliceString(0, doc.length, lineBreak(text) ?? undefined)).toBe(text);
    }
  });

  it("are saved byte for byte when a file is not touched", () => {
    const item: CodeContent = { ...stored, files: [{ name: "m", content: "a\r\nb\nc\rd\r" }] };
    expect(fromDraft(toDraft(item)).files).toEqual(item.files);
  });

  it("tell pure Windows and Unix breaks from mixed or lone carriage returns", () => {
    expect(lineBreak("a\r\nb\r\n")).toBe("\r\n");
    expect(lineBreak("a\nb\n")).toBe("\n");
    expect(lineBreak("no break")).toBe("\n");
    expect(lineBreak("a\r\nb\n")).toBeNull();
    expect(lineBreak("a\rb")).toBeNull();
    expect(lineBreak("a\r\nb\rc\r\n")).toBeNull();
    expect(lineBreak("a\r")).toBeNull();
  });

  it("tells which files changed without comparing the whole draft", () => {
    const opened = toDraft(stored);
    const draft = toDraft(stored);
    expect(draftChanged(opened, draft)).toBe(false);
    draft.files[1].content = "x";
    expect(fileChanged(opened, draft.files[0])).toBe(false);
    expect(fileChanged(opened, draft.files[1])).toBe(true);
    expect(draftChanged(opened, draft)).toBe(true);
    draft.files[1].content = "";
    expect(draftChanged(opened, draft)).toBe(false);
    draft.files[0].name = "renamed.lua";
    expect(fileChanged(opened, draft.files[0])).toBe(true);
    draft.files[0].name = "stack.lua";
    draft.files.push(newFile(draft.files));
    expect(fileChanged(opened, draft.files[2])).toBe(true);
    draft.files.pop();
    draft.files.pop();
    expect(draftChanged(opened, draft)).toBe(true);
  });
});

describe("checkFileName", () => {
  const files = [
    { id: 0, name: "main.lua", content: "" },
    { id: 1, name: "caf\u00e9.lua", content: "" },
  ];
  const check = (name: string, id = 5) => checkFileName(name, files, id);

  it("accepts a plain name and its own current name", () => {
    expect(check("util.js")).toBeNull();
    expect(checkFileName("main.lua", files, 0)).toBeNull();
  });
  it("refuses empty and edge spaces", () => {
    for (const name of ["", " a", "a ", "\u00a0"]) expect(check(name)).toBe("code.nameEmpty");
  });
  it("counts characters, not UTF-16 units", () => {
    expect(check("\u{1f600}".repeat(100))).toBeNull();
    expect(check("\u{1f600}".repeat(101))).toBe("code.nameLong");
    expect(check("a".repeat(100))).toBeNull();
    expect(check("a".repeat(101))).toBe("code.nameLong");
  });
  it("refuses separators and folder names", () => {
    for (const name of ["a/b", "a\\b", ".", ".."]) expect(check(name)).toBe("code.namePath");
    expect(check("...")).toBeNull();
  });
  it("refuses control characters and line separators", () => {
    for (const name of ["a\nb", "a\u0000b", "a\u007fb", "a\u0085b", "a\u2028b", "a\u2029b"])
      expect(check(name)).toBe("code.nameControl");
  });
  it("refuses invisible formatting characters", () => {
    for (const name of ["a\u200bb", "a\u202eb", "a\ufeffb", "a\u00adb", "a\u{e0041}b", "a\u{1d173}b"])
      expect(check(name)).toBe("code.nameInvisible");
  });
  it("refuses a name another file has, after NFC and case folding", () => {
    expect(check("MAIN.lua")).toBe("code.nameTaken");
    expect(check("cafe\u0301.lua")).toBe("code.nameTaken");
    expect(checkFileName("MAIN.lua", files, 0)).toBeNull();
  });
});
