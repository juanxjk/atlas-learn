// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ExampleChallenge } from "$lib/api";
import Challenges from "$lib/challenges/Challenges.svelte";
import { setLocale, t } from "$lib/i18n.svelte";

const api = {
  challenges: vi.fn(async () => []),
  exampleChallenges: vi.fn(async (): Promise<ExampleChallenge[]> => []),
  addExampleChallenges: vi.fn(async (keys: string[]) => keys.length),
};
vi.mock("$lib/context", () => ({ useApi: () => api }));
HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
  this.setAttribute("open", "");
};
HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
  this.removeAttribute("open");
  this.dispatchEvent(new Event("close"));
};

const row = (key: string, topic = "P > C > Arrays", added = false): ExampleChallenge => ({
  key,
  title: `title ${key}`,
  difficulty: "easy",
  tags: ["arrays"],
  topic,
  added,
});
const ROWS = [row("a"), row("b"), row("c", "P > C > Arrays", true), row("d", "P > C > Strings", true)];

const settle = () => new Promise((resolve) => setTimeout(resolve, 20));
const mounted: ReturnType<typeof mount>[] = [];
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
  setLocale("en");
});
beforeEach(() => {
  api.challenges.mockClear();
  api.exampleChallenges.mockReset();
  api.exampleChallenges.mockImplementation(async () => ROWS);
  api.addExampleChallenges.mockReset();
  api.addExampleChallenges.mockImplementation(async (keys) => keys.length);
});

/** The Challenges page with the picker open. */
async function open() {
  const added = vi.fn();
  const target = document.body.appendChild(document.createElement("div"));
  mounted.push(mount(Challenges, { target, props: { open: () => {}, added, importNew: () => {} } }));
  await settle();
  button(target, t("challenges.addExamples")).click();
  await settle();
  flushSync();
  return { target, added };
}
const button = (target: HTMLElement, text: string) =>
  [...target.querySelectorAll("button")].find((b) => b.textContent?.trim() === text)!;
const submit = (target: HTMLElement) => target.querySelector<HTMLButtonElement>("dialog .btn-primary")!;
const dialog = (target: HTMLElement) => target.querySelector("dialog");
const boxes = (target: HTMLElement) => [...target.querySelectorAll<HTMLInputElement>("dialog li input")];
const selectAll = (target: HTMLElement) => target.querySelector<HTMLInputElement>("dialog form > label input")!;
const groupBoxes = (target: HTMLElement) => [...target.querySelectorAll<HTMLInputElement>("dialog input[aria-label]")];
const click = (element: HTMLElement) => {
  element.click();
  flushSync();
};

describe("the example picker", () => {
  it("says it is loading, never that you have them all", async () => {
    api.exampleChallenges.mockImplementation(() => new Promise(() => {}));
    const { target } = await open();
    expect(target.textContent).toContain("Loading the examples");
    expect(target.textContent).not.toContain("You already have all");
    expect(submit(target).disabled).toBe(true);
  });

  it("offers Close when loading fails", async () => {
    api.exampleChallenges.mockRejectedValue({ message: "boom" });
    const { target } = await open();
    expect(target.textContent).toContain("boom");
    expect(target.textContent).not.toContain("You already have all");
    expect(submit(target)).toBeNull();
    click(button(target, "Close"));
    expect(dialog(target)).toBeNull();
  });

  it("disables what is in the library and gives a full group no box", async () => {
    const { target } = await open();
    expect(boxes(target).map((b) => [b.checked, b.disabled])).toEqual([
      [false, false],
      [false, false],
      [false, true],
      [false, true],
    ]);
    expect(groupBoxes(target).map((b) => b.getAttribute("aria-label"))).toEqual(["All in P > C > Arrays"]);
    expect(target.textContent).toContain("Select all (2 not added yet)");
    expect(target.textContent).toContain("In your library");
    expect(submit(target).textContent).toContain("Add 0 challenges");
    expect(submit(target).disabled).toBe(true);
  });

  it("says you have them all, with every row disabled and a list the keyboard reaches", async () => {
    api.exampleChallenges.mockImplementation(async () => ROWS.map((r) => ({ ...r, added: true })));
    const { target } = await open();
    expect(target.textContent).toContain("You already have all the example challenges.");
    expect(boxes(target).every((b) => b.disabled)).toBe(true);
    expect(groupBoxes(target)).toEqual([]);
    expect(target.querySelector("dialog [role=region]")!.getAttribute("tabindex")).toBe("0");
  });

  it("counts one row left", async () => {
    api.exampleChallenges.mockImplementation(async () => [row("a"), row("c", "P > C > Arrays", true)]);
    const { target } = await open();
    expect(target.textContent).toContain("Select all (1 not added yet)");
    click(selectAll(target));
    expect(submit(target).textContent).toContain("Add 1 challenge");
  });

  it("shows a mixed state after select all and one untick, and never sends added rows", async () => {
    const { target } = await open();
    click(selectAll(target));
    expect([selectAll(target).checked, selectAll(target).indeterminate]).toEqual([true, false]);
    expect(boxes(target).map((b) => b.checked)).toEqual([true, true, false, false]);
    click(boxes(target)[0]);
    for (const box of [selectAll(target), groupBoxes(target)[0]])
      expect([box.checked, box.indeterminate]).toEqual([false, true]);
    click(submit(target));
    await settle();
    expect(api.addExampleChallenges).toHaveBeenCalledExactlyOnceWith(["b"]);
  });

  it("ticks and unticks one group", async () => {
    const { target } = await open();
    click(groupBoxes(target)[0]);
    expect(boxes(target).map((b) => b.checked)).toEqual([true, true, false, false]);
    click(groupBoxes(target)[0]);
    expect(boxes(target).some((b) => b.checked)).toBe(false);
  });

  it("sends one request for a double submit, and none with nothing ticked", async () => {
    const { target } = await open();
    const form = target.querySelector("form")!;
    form.requestSubmit();
    expect(api.addExampleChallenges).not.toHaveBeenCalled();
    click(boxes(target)[0]);
    let finish = (_count: number) => {};
    api.addExampleChallenges.mockImplementation(() => new Promise<number>((resolve) => (finish = resolve)));
    form.requestSubmit();
    form.requestSubmit();
    flushSync();
    expect(api.addExampleChallenges).toHaveBeenCalledOnce();
    expect(boxes(target).every((b) => b.disabled)).toBe(true);
    expect(button(target, "Cancel").disabled).toBe(true);
    const esc = new Event("cancel", { cancelable: true });
    dialog(target)!.dispatchEvent(esc);
    expect(esc.defaultPrevented).toBe(true);
    finish(1);
    await settle();
    expect(dialog(target)).toBeNull();
  });

  it("reports on the page when the dialog was closed before the answer came", async () => {
    const { target, added } = await open();
    click(boxes(target)[0]);
    let fail = (_error: unknown) => {};
    api.addExampleChallenges.mockImplementation(() => new Promise<number>((_resolve, reject) => (fail = reject)));
    click(submit(target));
    // A browser may close the dialog on a second Esc.
    dialog(target)!.close();
    flushSync();
    expect(dialog(target)).toBeNull();
    api.challenges.mockClear();
    fail({ message: "disk full" });
    await settle();
    expect(target.textContent).toContain("disk full");
    expect(api.challenges).toHaveBeenCalledOnce();
    expect(added).toHaveBeenCalledOnce();
  });

  it("shows the notice on the page when closed early and the add succeeds", async () => {
    const { target } = await open();
    click(boxes(target)[0]);
    let finish = (_count: number) => {};
    api.addExampleChallenges.mockImplementation(() => new Promise<number>((resolve) => (finish = resolve)));
    click(submit(target));
    dialog(target)!.close();
    flushSync();
    finish(1);
    await settle();
    expect(target.querySelector("[role=status]")!.textContent).toBe("Added 1 example challenge.");
  });

  it("keeps the list, the error and the buttons when the reload after a failure fails too", async () => {
    const { target } = await open();
    click(boxes(target)[0]);
    api.addExampleChallenges.mockRejectedValue({ message: "boom" });
    api.exampleChallenges.mockRejectedValue({ message: "again" });
    click(submit(target));
    await settle();
    expect(target.querySelector("dialog [role=alert]")!.textContent).toBe("boom");
    expect(boxes(target).some((b) => b.checked)).toBe(true);
    expect(submit(target).disabled).toBe(false);
    expect(document.activeElement).toBe(submit(target));
  });

  it("does not add on Enter in a checkbox", async () => {
    const { target } = await open();
    for (const box of boxes(target).filter((b) => !b.disabled)) {
      const enter = new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true });
      box.dispatchEvent(enter);
      expect(enter.defaultPrevented).toBe(true);
    }
  });

  it("stays open on a failure, reloads both lists and keeps the ticks still possible", async () => {
    const { target, added } = await open();
    click(selectAll(target));
    api.addExampleChallenges.mockRejectedValue({ message: "boom" });
    api.exampleChallenges.mockImplementation(async () => [{ ...ROWS[0], added: true }, ...ROWS.slice(1)]);
    api.challenges.mockClear();
    click(submit(target));
    await settle();
    expect(dialog(target)).not.toBeNull();
    expect(target.querySelector("dialog [role=alert]")!.textContent).toBe("boom");
    expect(boxes(target).map((b) => [b.checked, b.disabled])).toEqual([
      [false, true],
      [true, false],
      [false, true],
      [false, true],
    ]);
    expect(api.challenges).toHaveBeenCalledOnce();
    expect(added).toHaveBeenCalledOnce();
    click(button(target, "Cancel"));
    expect(dialog(target)).toBeNull();
  });

  it("says how many were added, in each language", async () => {
    const said = {
      en: [
        "Nothing was added: you already have the challenges you chose.",
        "Added 1 example challenge.",
        "Added 2 example challenges.",
        "Added 31 example challenges.",
      ],
      "pt-BR": [
        "Nada foi adicionado: você já tem os desafios escolhidos.",
        "1 desafio de exemplo adicionado.",
        "2 desafios de exemplo adicionados.",
        "31 desafios de exemplo adicionados.",
      ],
      es: [
        "No se añadió nada: ya tienes los desafíos que elegiste.",
        "Se añadió 1 desafío de ejemplo.",
        "Se añadieron 2 desafíos de ejemplo.",
        "Se añadieron 31 desafíos de ejemplo.",
      ],
    } as const;
    for (const locale of ["en", "pt-BR", "es"] as const) {
      setLocale(locale);
      for (const [at, count] of [0, 1, 2, 31].entries()) {
        api.addExampleChallenges.mockImplementation(async () => count);
        const { target, added } = await open();
        click(boxes(target)[0]);
        click(submit(target));
        await settle();
        expect(dialog(target)).toBeNull();
        expect(target.querySelector("[role=status]")!.textContent).toBe(said[locale][at]);
        expect(added).toHaveBeenCalledOnce();
      }
    }
  });
});
