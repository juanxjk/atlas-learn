// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import type { NotePhrase } from "./api";
import { render } from "./markdown";
import { contextAround, markPhrases } from "./markPhrases";
import { targetsIn, trimmed } from "./removal";

const entry = (shown: string, meaning = "", places: { nth: number; before: string; after: string }[] = []): NotePhrase => ({ shown, norm: shown, meaning, color: "", places });
function page(text: string, entries: NotePhrase[]) {
  const box = document.createElement("div");
  box.innerHTML = render(text);
  const places = new Map(entries.filter((e) => e.places.length).map((e) => [e.shown, e.places] as const));
  markPhrases(box, entries.map((e) => e.shown), "en", places);
  return { box, of: (phrase: string) => entries.find((e) => e.shown === phrase) };
}
const range = (box: HTMLElement, text: string, extra = 0) => {
  const from = box.textContent!.indexOf(text);
  return { from, to: from + text.length + extra };
};

describe("targetsIn", () => {
  it("finds every highlight fully inside the selection, once, and ignores those outside", () => {
    const { box, of } = page("the quick brown fox jumps over", [entry("quick"), entry("brown"), entry("fox"), entry("over")]);
    const { from, to } = range(box, "quick brown fox");
    const t = targetsIn(box, from, to, of);
    expect(t.removals.map((r) => r.norm)).toEqual(["quick", "brown", "fox"]);
    expect(t.removals.every((r) => r.place === null)).toBe(true);
    expect(t.partial).toBe(0);
  });

  it("keeps a highlight the selection only cuts, and says how many", () => {
    const { box, of } = page("a big red bus stop", [entry("big red bus"), entry("stop")]);
    const from = box.textContent!.indexOf("red bus");
    const t = targetsIn(box, from, box.textContent!.indexOf("stop") + 4, of);
    expect(t.removals.map((r) => r.norm)).toEqual(["stop"]);
    expect(t.partial).toBe(1);
  });

  it("counts a highlight drawn as several pieces once, and one that is covered not at all", () => {
    const { box, of } = page("bread with butter", [entry("bread with butter"), entry("butter")]);
    const t = targetsIn(box, 0, box.textContent!.length, of);
    expect(t.removals.map((r) => r.norm).sort()).toEqual(["bread with butter", "butter"]);
    // A phrase that another covers completely has no mark: it cannot be seen, so it is not a target.
    const covered = page("a big bus stop", [entry("bus", "", [{ nth: 0, before: "a big ", after: " stop" }]), entry("big bus stop", "", [{ nth: 0, before: "a ", after: " " }])]);
    const c = targetsIn(covered.box, 0, covered.box.textContent!.length, covered.of);
    expect(c.removals.map((r) => r.norm)).toEqual(["big bus stop"]);
  });

  it("removes a place highlight by its place, and a phrase that loses all its places goes entirely", () => {
    const probe = document.createElement("div");
    probe.innerHTML = render("bus and a bus");
    const text = probe.textContent!;
    const first = { nth: 0, ...contextAround(text, 0, 3) };
    const second = { nth: 1, ...contextAround(text, text.lastIndexOf("bus"), text.lastIndexOf("bus") + 3) };
    const { box, of } = page("bus and a bus", [entry("bus", "ônibus", [first, second])]);
    const one = targetsIn(box, 0, 3, of);
    expect(one.removals).toEqual([{ norm: "bus", place: first }]);
    // One of two places goes: the phrase and its note stay.
    expect(one.notes).toBe(0);
    const both = targetsIn(box, 0, box.textContent!.length, of);
    expect(both.removals.length).toBe(2);
    expect(both.notes).toBe(1);
  });

  it("counts the notes of an everywhere highlight, and says when it also goes elsewhere", () => {
    const { box, of } = page("the bus is late. the bus is full.", [entry("bus", "ônibus")]);
    const t = targetsIn(box, 0, box.textContent!.indexOf("late") + 4, of);
    expect(t.removals).toEqual([{ norm: "bus", place: null }]);
    expect(t.notes).toBe(1);
    expect(t.elsewhere).toBe(1);
    // A cut copy of an everywhere highlight is not "kept": it goes with the phrase.
    expect(t.partial).toBe(0);
  });

  it("trims spaces and punctuation from the ends of a selection", () => {
    expect(trimmed("  hello, world! ", 0, 16)).toEqual({ from: 2, to: 14 });
    expect(trimmed("abc", 1, 2)).toEqual({ from: 1, to: 2 });
    expect(trimmed("...", 0, 3)).toEqual({ from: 3, to: 3 });
  });
});
