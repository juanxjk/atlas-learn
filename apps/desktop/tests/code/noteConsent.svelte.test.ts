// @vitest-environment jsdom
// The tick for code from notes that did not start in the app: what it is keyed by, what it warns about, and that it is
// never stored.
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

import ConsentGate from "$lib/code/ConsentGate.svelte";
import { drafts } from "$lib/drafts.svelte";
import { setLocale, t } from "$lib/i18n.svelte";
import { createOwnership, hasHiddenCharacters, hasRead, noteConsentKey, setRead } from "$lib/code/noteConsent.svelte";

const lua = (text: string) => ({ lang: "lua", run: "lua" as const, text });
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));
const mounted: ReturnType<typeof mount>[] = [];

beforeEach(() => {
  invoke.mockReset();
  for (const key of Object.keys(drafts.accepted)) delete drafts.accepted[key];
  localStorage.clear();
  setLocale("en");
});
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

describe("the tick for code in a note", () => {
  it("is keyed by profile, note, language and exact text, and by nothing that a highlight changes", () => {
    const key = noteConsentKey("p1", 7, lua("print(1)"));
    setRead(key, true);
    expect(hasRead(key)).toBe(true);
    // The same block after a highlight was added elsewhere in the note: the same key.
    expect(hasRead(noteConsentKey("p1", 7, lua("print(1)")))).toBe(true);
    // Two identical blocks of the note share it.
    expect(noteConsentKey("p1", 7, lua("print(1)"))).toBe(key);
    for (const other of [
      noteConsentKey("p2", 7, lua("print(1)")),
      noteConsentKey("p1", 8, lua("print(1)")),
      noteConsentKey("p1", 7, { lang: "js", run: "javascript", text: "print(1)" }),
      noteConsentKey("p1", 7, lua("print(2)")),
      noteConsentKey("p1", 7, lua("print(1) ")),
    ]) {
      expect(hasRead(other), other).toBe(false);
    }
    setRead(key, false);
    expect(hasRead(key)).toBe(false);
  });

  it("cannot be shared by a decoy block whose fence word holds the separator", () => {
    // The fence word is the note author's: it may hold any character the key is built with.
    const decoy = { lang: "lua:while(true)do;end--", run: null, text: "print(1)" };
    const real = lua("while(true)do;end--:print(1)");
    expect(noteConsentKey("p", 1, decoy)).not.toBe(noteConsentKey("p", 1, real));
    setRead(noteConsentKey("p", 1, decoy), true);
    expect(hasRead(noteConsentKey("p", 1, real))).toBe(false);
    // Nor by a profile name or a text that holds it.
    expect(noteConsentKey("a:1", 2, lua("x"))).not.toBe(
      noteConsentKey("a", 1, { lang: "2:lua", run: null, text: "x" }),
    );
    expect(noteConsentKey("p", 1, { lang: 'lua","x', run: null, text: "y" })).not.toBe(
      noteConsentKey("p", 1, { lang: "lua", run: null, text: 'x","y' }),
    );
  });

  it("keys a language by how it runs, and other code by its fence word", () => {
    expect(noteConsentKey("p", 1, { lang: "mjs", run: "javascript", text: "x" })).toBe(
      noteConsentKey("p", 1, { lang: "js", run: "javascript", text: "x" }),
    );
    expect(noteConsentKey("p", 1, { lang: "python", run: null, text: "x" })).not.toBe(
      noteConsentKey("p", 1, { lang: "ruby", run: null, text: "x" }),
    );
  });

  it("is never stored: ticking calls nothing and writes nothing to the device", () => {
    setRead(noteConsentKey("p", 1, lua("x")), true);
    expect(invoke).not.toHaveBeenCalled();
    expect(localStorage.length).toBe(0);
  });

  it("warns about invisible and text-direction characters", () => {
    // Default-ignorable characters that are not Cf draw nothing too: the Hangul filler, a variation selector, a tag.
    for (const text of [
      "a\u202Eb",
      "zero\u200Bwidth",
      "\uFEFFbom",
      "iso\u2066late\u2069",
      "soft\u00ADhyphen",
      "x\u3164=1",
      "a\uFE0Fb",
      "a\u{E0061}b",
      "\u115Fx",
    ]) {
      expect(hasHiddenCharacters(text), JSON.stringify(text)).toBe(true);
    }
    for (const text of ["print('olá')", "tab\there", "line\nbreak", "مرحبا", "😀"]) {
      expect(hasHiddenCharacters(text), JSON.stringify(text)).toBe(false);
    }
  });
});

describe("whether a note is the user's own", () => {
  it("is not while the answer is pending or when it failed, and asks once per version", async () => {
    let answer!: (own: boolean) => void;
    const ask = vi.fn((id: number, _revision: number) =>
      id === 1 ? new Promise<boolean>((resolve) => (answer = resolve)) : Promise.reject(new Error("gone")),
    );
    const ownership = createOwnership(ask);
    expect(ownership.own(1, 1)).toBe(false);
    ownership.want(1, 1);
    ownership.want(1, 1);
    expect(ask).toHaveBeenCalledTimes(1);
    // The core is told the version on show, so it never answers for a text saved since.
    expect(ask).toHaveBeenLastCalledWith(1, 1);
    expect(ownership.own(1, 1)).toBe(false);
    answer(true);
    await settle();
    expect(ownership.own(1, 1)).toBe(true);
    // Another version is asked again: an import may have replaced the note.
    expect(ownership.own(1, 2)).toBe(false);
    ownership.want(2, 1);
    await settle();
    expect(ownership.own(2, 1)).toBe(false);
  });

  it("drops an answer that arrives after the screen was left", async () => {
    let answer!: (own: boolean) => void;
    const ownership = createOwnership(() => new Promise<boolean>((resolve) => (answer = resolve)));
    ownership.want(1, 1);
    ownership.dispose();
    answer(true);
    await settle();
    expect(ownership.own(1, 1)).toBe(false);
  });
});

describe("the gate", () => {
  function open(props: Partial<{ warning: string }> = {}) {
    const target = document.body.appendChild(document.createElement("div"));
    const state = $state({ accepted: false });
    const accept = vi.fn((value: boolean) => (state.accepted = value));
    mounted.push(
      mount(ConsentGate, {
        target,
        props: {
          // As a component passes them: read again when the language changes.
          get heading() {
            return t("noteCode.consentHeading");
          },
          get body() {
            return t("noteCode.consentBody");
          },
          get label() {
            return t("noteCode.accept");
          },
          get accepted() {
            return state.accepted;
          },
          accept,
          ...props,
        },
      }),
    );
    flushSync();
    return { target, accept, state };
  }

  it("reports each change of its tick", () => {
    const { target, accept, state } = open();
    const box = target.querySelector<HTMLInputElement>("input[type=checkbox]")!;
    box.click();
    flushSync();
    expect(accept).toHaveBeenLastCalledWith(true);
    expect(state.accepted).toBe(true);
    box.click();
    flushSync();
    expect(accept).toHaveBeenLastCalledWith(false);
  });

  it("never takes the focus itself (the tools give it), and shows the warning only when there is one", () => {
    const { target } = open();
    expect(document.activeElement).not.toBe(target.querySelector("input"));
    expect(target.querySelector("[data-warning]")).toBeNull();
    const warned = open({ warning: t("noteCode.hidden") });
    expect(warned.target.querySelector("[data-warning]")?.textContent).toBe(t("noteCode.hidden"));
  });

  it("follows the interface language", () => {
    const { target } = open();
    setLocale("pt-BR");
    flushSync();
    expect(target.textContent).toContain(t("noteCode.accept"));
    expect(target.textContent).toContain("Li este código");
  });
});
