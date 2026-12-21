// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { drillKey, editorKey, isSaveChord, surroundings, type DrillState, type Key, type Surroundings, isInsertTimeChord } from "./shortcuts";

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

const free: Surroundings = { typing: false, control: false, overlay: false };
const card: DrillState = { kind: "card", busy: false, revealed: false, options: 0, picked: false, answered: false, canSkip: false };
const shown: DrillState = { ...card, revealed: true };
const question: DrillState = { ...card, kind: "multiple_choice", options: 4 };
const picked: DrillState = { ...question, picked: true };
const answered: DrillState = { ...picked, answered: true };

const states = { card, shown, question, picked, answered };
const withSkip = { card: { ...card, canSkip: true }, shown: { ...shown, canSkip: true }, question: { ...question, canSkip: true } };
const every = [...Object.values(states), ...Object.values(withSkip)];
const keys = [" ", "Enter", "0", "1", "2", "3", "4", "5", "g", "G", "a", "s", "S", "Escape"];

describe("drill keys", () => {
  it("do exactly these things in each state and nothing else", () => {
    const pick = (position: number) => ({ do: "pick", position });
    const picks = { "1": pick(0), "2": pick(1), "3": pick(2), "4": pick(3) };
    const expected = {
      card: { " ": { do: "reveal" }, Enter: { do: "reveal" } },
      shown: { "1": { do: "again" }, "2": { do: "good" } },
      question: picks,
      picked: { ...picks, Enter: { do: "answer" }, g: { do: "guess" }, G: { do: "guess" } },
      answered: { Enter: { do: "next" } },
    };
    for (const [name, state] of Object.entries(states)) {
      const found = Object.fromEntries(
        keys.flatMap((key) => {
          const action = drillKey(press(key), state, free);
          return action ? [[key, action]] : [];
        }),
      );
      expect(found, name).toEqual(expected[name as keyof typeof expected]);
    }
  });

  it("skip with S, before an answer is given and only when another item is left", () => {
    const open = { card, shown, question, picked };
    for (const [name, state] of Object.entries(open)) {
      expect(drillKey(press("s"), { ...state, canSkip: true }, free), name).toEqual({ do: "skip" });
      expect(drillKey(press("S"), { ...state, canSkip: true }, free), name).toEqual({ do: "skip" });
      expect(drillKey(press("s"), state, free), `${name}, last item`).toBeNull();
    }
    expect(drillKey(press("s"), { ...answered, canSkip: true }, free)).toBeNull();
  });

  it("do nothing on repeat, composition, a handled event or any modifier", () => {
    const flags = ["repeat", "isComposing", "defaultPrevented", "ctrlKey", "metaKey", "altKey", "shiftKey"] as const;
    for (const flag of flags)
      for (const state of every)
        for (const key of keys) expect(drillKey(press(key, { [flag]: true }), state, free), `${flag} ${key}`).toBeNull();
  });

  it("do nothing while typing, behind a dialog or menu, or while saving", () => {
    for (const state of every)
      for (const key of keys) {
        expect(drillKey(press(key), state, { ...free, typing: true })).toBeNull();
        expect(drillKey(press(key), state, { ...free, overlay: true })).toBeNull();
        expect(drillKey(press(key), { ...state, busy: true }, free)).toBeNull();
      }
  });

  it("leave Space and Enter to a focused control, but keep the digits", () => {
    const onButton = { ...free, control: true };
    for (const state of Object.values(states))
      for (const key of [" ", "Enter"]) expect(drillKey(press(key), state, onButton)).toBeNull();
    expect(drillKey(press("2"), shown, onButton)).toEqual({ do: "good" });
  });
});

describe("note editor keys", () => {
  const idle = { busy: false, mac: true };
  const outside = { ...free, inside: false };
  const inField = { ...free, typing: true, inside: true };
  const save = press("s", { metaKey: true });

  it("saves with the platform's own modifier only", () => {
    expect(editorKey(save, idle, inField)).toBe("save");
    expect(editorKey(press("S", { metaKey: true }), idle, outside)).toBe("save");
    expect(editorKey(press("s", { ctrlKey: true }), { ...idle, mac: false }, inField)).toBe("save");
    for (const extra of [{}, { ctrlKey: true }, { metaKey: true, ctrlKey: true }, { metaKey: true, altKey: true }, { metaKey: true, shiftKey: true }])
      expect(editorKey(press("s", extra), idle, inField), JSON.stringify(extra)).toBeNull();
    expect(isSaveChord(press("s", { metaKey: true }), false)).toBe(false);
  });

  it("does not save from a field that is not part of the editor", () => {
    expect(editorKey(save, idle, { ...inField, inside: false })).toBeNull();
  });

  it("cancels with Escape only outside fields and editors", () => {
    expect(editorKey(press("Escape"), idle, outside)).toBe("cancel");
    expect(editorKey(press("Escape"), idle, { ...free, control: true, inside: true })).toBe("cancel");
    expect(editorKey(press("Escape"), idle, inField)).toBeNull();
    expect(editorKey(press("Escape", { shiftKey: true }), idle, outside)).toBeNull();
    expect(editorKey(press("Enter"), idle, outside)).toBeNull();
  });

  it("does nothing on repeat, composition, a handled event, a dialog or while saving", () => {
    for (const key of [save, press("Escape")]) {
      for (const flag of ["repeat", "isComposing", "defaultPrevented"] as const)
        expect(editorKey({ ...key, [flag]: true }, idle, outside), flag).toBeNull();
      expect(editorKey(key, idle, { ...outside, overlay: true })).toBeNull();
      expect(editorKey(key, { ...idle, busy: true }, outside)).toBeNull();
    }
  });
});

describe("surroundings of a key press", () => {
  const page = (html: string) => {
    const doc = document.implementation.createHTMLDocument();
    doc.body.innerHTML = html;
    return doc;
  };
  const around = (html: string) => {
    const doc = page(html);
    return surroundings(doc.querySelector("#at") ?? doc.body, doc);
  };

  it("counts fields and editors as typing", () => {
    for (const html of [
      '<input id="at">',
      '<input id="at" type="checkbox">',
      '<textarea id="at"></textarea>',
      '<select id="at"></select>',
      '<div contenteditable="true"><b id="at">x</b></div>',
      '<div contenteditable=""><b id="at">x</b></div>',
      '<div class="cm-editor"><div id="at"></div></div>',
    ])
      expect(around(html).typing, html).toBe(true);
    expect(around('<p id="at">text</p>').typing).toBe(false);
  });

  it("knows a focused control", () => {
    expect(around('<button><span id="at">Next</span></button>').control).toBe(true);
    expect(around('<details><summary id="at">Answer</summary></details>').control).toBe(true);
    expect(around('<main id="at"></main>').control).toBe(false);
  });

  it("sees an open dialog or menu anywhere on the page", () => {
    for (const html of ["<dialog open></dialog>", '<div role="alertdialog"></div>', '<div class="menu"></div>', '<div class="phrase-toolbar"></div>'])
      expect(around(html).overlay, html).toBe(true);
    expect(around("<dialog></dialog>").overlay).toBe(false);
  });
});

describe("the video time chord", () => {
  const press = (over = {}) => ({ key: "†", code: "KeyT", repeat: false, ctrlKey: false, metaKey: false, altKey: true, shiftKey: false, isComposing: false, defaultPrevented: false, ...over });
  it("is Alt and the T key, whatever character it types", () => {
    expect(isInsertTimeChord(press())).toBe(true);
    expect(isInsertTimeChord(press({ key: "t" }))).toBe(true);
    for (const other of [{ altKey: false }, { ctrlKey: true }, { metaKey: true }, { shiftKey: true }, { repeat: true }, { code: "KeyY" }, { defaultPrevented: true }]) expect(isInsertTimeChord(press(other))).toBe(false);
  });
});
