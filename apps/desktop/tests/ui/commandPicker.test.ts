import { describe, expect, it } from "vitest";
import { filterCommands, isPickerChord, type Command } from "$lib/ui/commandPicker";
import type { Key } from "$lib/shortcuts";

const press = (key: string, extra: Partial<Key> = {}): Key => ({
  key,
  repeat: false,
  ctrlKey: false,
  metaKey: false,
  altKey: false,
  shiftKey: false,
  isComposing: false,
  defaultPrevented: false,
  ...extra,
});

const cmd = (label: string, hint?: string): Command => ({ id: label, label, hint, run: () => {} });
const ids = (list: Command[]) => list.map((c) => c.id);

describe("picker chord", () => {
  it("is Cmd+K on a Mac and Ctrl+K elsewhere, and nothing else", () => {
    expect(isPickerChord(press("k", { metaKey: true }), true)).toBe(true);
    expect(isPickerChord(press("K", { metaKey: true }), true)).toBe(true);
    expect(isPickerChord(press("k", { ctrlKey: true }), true)).toBe(false);
    expect(isPickerChord(press("k", { ctrlKey: true }), false)).toBe(true);
    expect(isPickerChord(press("k", { metaKey: true }), false)).toBe(false);
    expect(isPickerChord(press("k"), false)).toBe(false);
    expect(isPickerChord(press("j", { ctrlKey: true }), false)).toBe(false);
  });

  it("ignores extra modifiers, key repeat and text composition", () => {
    expect(isPickerChord(press("k", { ctrlKey: true, shiftKey: true }), false)).toBe(false);
    expect(isPickerChord(press("k", { ctrlKey: true, altKey: true }), false)).toBe(false);
    expect(isPickerChord(press("k", { ctrlKey: true, repeat: true }), false)).toBe(false);
    expect(isPickerChord(press("k", { ctrlKey: true, isComposing: true }), false)).toBe(false);
  });
});

describe("filtering commands", () => {
  const all = [cmd("Settings"), cmd("Scratchpad"), cmd("Import"), cmd("Go to Algebra", "Math > Algebra")];

  it("keeps everything for an empty query", () => {
    expect(filterCommands(all, "")).toBe(all);
    expect(filterCommands(all, "   ")).toBe(all);
  });

  it("matches without case or accents", () => {
    expect(ids(filterCommands([cmd("Configurações")], "CONFIGURACOES"))).toEqual(["Configurações"]);
  });

  it("puts a run of letters before letters spread out", () => {
    expect(ids(filterCommands(all, "set"))[0]).toBe("Settings");
    expect(ids(filterCommands(all, "stg"))).toEqual(["Settings"]);
  });

  it("matches every word, in any order, and the hint", () => {
    expect(ids(filterCommands(all, "algebra go"))).toEqual(["Go to Algebra"]);
    expect(ids(filterCommands(all, "math"))).toEqual(["Go to Algebra"]);
  });

  it("drops what does not match and keeps the given order on a tie", () => {
    expect(filterCommands(all, "zzz")).toEqual([]);
    expect(ids(filterCommands([cmd("b one"), cmd("a one")], "one"))).toEqual(["b one", "a one"]);
  });
});
