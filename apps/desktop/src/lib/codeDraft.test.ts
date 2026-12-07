import { describe, expect, it } from "vitest";
import type { CodeContent } from "./api";
import { fromDraft, newFile, toDraft } from "./codeDraft";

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
    expect(fromDraft(toDraft(stored), stored)).toStrictEqual(stored);
  });

  it("keeps file identity out of what is saved and splits new tags", () => {
    const draft = toDraft();
    draft.tags = " x, y,, ";
    expect(fromDraft(draft)).toStrictEqual({
      type: "code",
      title: "",
      description: "",
      tags: ["x", "y"],
      files: [{ name: "untitled.txt", content: "" }],
    });
  });

  it("gives an added file its own id and a name not yet used", () => {
    const { files } = toDraft(stored);
    expect(newFile(files)).toEqual({ id: 2, name: "untitled.txt", content: "" });
    files[0].name = "UNTITLED.txt";
    files[1].name = "untitled-2.txt";
    expect(newFile(files).name).toBe("untitled-3.txt");
    expect(newFile([]).id).toBe(0);
  });
});
