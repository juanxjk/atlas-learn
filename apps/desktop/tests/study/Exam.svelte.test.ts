// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import CloseDialog from "$lib/shell/CloseDialog.svelte";
import { closeRequested, closing } from "$lib/closeGuard.svelte";
import { unsaved } from "$lib/unsaved.svelte";
import Workspace from "$lib/shell/Workspace.svelte";

const topic = (id: number, name: string) => ({
  id,
  name,
  notes: 0,
  cards: 0,
  questions: 1,
  challenges: 0,
  drawings: 0,
  code: 0,
  due: 0,
  trashed: 0,
  learned: 0,
  children: [],
});
const calls: Record<string, ReturnType<typeof vi.fn>> = {};
const answers: Record<string, unknown> = {};
const api = new Proxy({}, { get: (_, name: string) => (calls[name] ??= vi.fn(async () => answers[name] ?? [])) });
vi.mock("$lib/context", () => ({ useApi: () => api, provideApi: () => api }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    destroy: vi.fn(),
    setTitle: vi.fn(async () => {}),
    onFocusChanged: vi.fn(async () => () => {}),
  }),
}));

const settle = () => new Promise((resolve) => setTimeout(resolve, 20));
let target: HTMLElement;
let mounted: ReturnType<typeof mount>[] = [];

beforeAll(() => {
  HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
    this.open = true;
  };
  HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
    this.open = false;
  };
});

beforeEach(() => {
  for (const name of Object.keys(calls)) delete calls[name];
  Object.assign(answers, {
    topics: [topic(7, "Art"), topic(8, "Biology")],
    items: [],
    importPrompt: "",
    examPool: { available: 1, learned_excluded: 0 },
    startExam: {
      id: 1,
      requested: 1,
      questions: [
        {
          prompt: "Which?",
          options: [
            { index: 0, text: "one" },
            { index: 1, text: "two" },
          ],
        },
      ],
    },
    submitExam: { percent: 100, correct: 1, total: 1, review: [] },
    trashTopic: 3,
    restoreEntry: { outcome: "topic", id: 8, renamed: null },
  });
  target = document.body.appendChild(document.createElement("div"));
  mounted = [mount(Workspace, { target, props: { profile: "p" } })];
});

afterEach(() => {
  for (const one of mounted) unmount(one);
  document.body.innerHTML = "";
  Object.assign(unsaved, { dirty: false, pasted: false, exam: false, pending: null });
  closing.asked = false;
});

async function press(name: string) {
  const found = [...document.body.querySelectorAll("button, [role=menuitem]")].find((one) =>
    (one.getAttribute("aria-label") ?? one.textContent!.trim()).startsWith(name),
  );
  if (!found) throw new Error(`no button "${name}"`);
  (found as HTMLElement).click();
  await settle();
  flushSync();
}

const asked = () => target.querySelector("[role=alertdialog]")?.textContent ?? "";
const inExam = () => !!target.querySelector("button.option");

async function start() {
  await settle();
  await press("Exam");
  await press("Start");
  expect(inExam()).toBe(true);
}

async function remove(name: string) {
  await press(`More actions for ${name}`);
  await press("Delete");
}

describe("leaving an exam", () => {
  it("asks nothing before the start", async () => {
    await settle();
    await press("Exam");
    await press("Browse");
    expect(asked()).toBe("");
    expect(target.querySelector("button.option")).toBeNull();
  });

  it("asks mid-exam, keeps the answers on Stay and leaves on Leave", async () => {
    await start();
    await press("one");
    await press("Browse");
    expect(asked()).toContain("Leave the exam?");
    await press("Stay in the exam");
    expect(target.querySelector("button.option.picked")).not.toBeNull();
    for (const way of ["Study tools", "Import", "Settings", "Help", "Trash", "Drill"]) {
      await press(way);
      expect(asked(), way).toContain("Leave the exam?");
      await press("Stay in the exam");
    }
    await press("Biology");
    expect(asked()).toContain("Leave the exam?");
    await press("Leave exam");
    expect(inExam()).toBe(false);
    expect(unsaved.exam).toBe(false);
  });

  it("asks nothing after the result", async () => {
    await start();
    await press("Submit exam");
    await press("Browse");
    expect(asked()).toBe("");
  });

  it("still asks when the submit failed", async () => {
    calls.submitExam = vi.fn(async () => {
      throw new Error("no");
    });
    await start();
    await press("Submit exam");
    await press("Browse");
    expect(asked()).toContain("Leave the exam?");
  });

  it("asks before deleting the open topic, and again after the dialog was cancelled", async () => {
    await start();
    await remove("Art");
    expect(asked()).toContain("Leave the exam?");
    expect(target.querySelector("dialog")).toBeNull();
    await press("Leave exam");
    await press("Cancel");
    expect(inExam()).toBe(true);
    await press("Browse");
    expect(asked()).toContain("Leave the exam?");
  });

  it("goes on through deleting another topic and undoing it", async () => {
    await start();
    await press("one");
    await remove("Biology");
    expect(asked()).toBe("");
    target.querySelector("dialog form")!.dispatchEvent(new Event("submit", { cancelable: true, bubbles: true }));
    await settle();
    flushSync();
    expect(calls.trashTopic).toHaveBeenCalled();
    await press("Undo");
    expect(target.querySelector("button.option.picked")).not.toBeNull();
  });

  describe("with topics inside topics", () => {
    const family = () => [
      { ...topic(1, "Parent"), children: [{ ...topic(2, "Child"), children: [topic(3, "Grandchild")] }] },
      topic(8, "Biology"),
    ];
    const open = () => target.querySelector("main header h2")?.textContent;
    const confirm = async () => {
      target.querySelector("dialog form")!.dispatchEvent(new Event("submit", { cancelable: true, bubbles: true }));
      await settle();
      flushSync();
    };
    async function openTopic(name: string) {
      answers.topics = family();
      // The tree was read with the earlier list: a return to the same screen reads it again.
      unmount(mounted.pop()!);
      target.innerHTML = "";
      mounted.push(mount(Workspace, { target, props: { profile: "p" } }));
      await settle();
      await press(name);
      expect(open()).toBe(name);
    }

    it("asks before deleting a parent of the open topic", async () => {
      await openTopic("Child");
      await press("Exam");
      await press("Start");
      await remove("Parent");
      expect(asked()).toContain("Leave the exam?");
    });

    it("goes on through deleting a topic inside the open one", async () => {
      await openTopic("Parent");
      await press("Exam");
      await press("Start");
      await remove("Child");
      expect(asked()).toBe("");
      await confirm();
      expect(open()).toBe("Parent");
      expect(inExam()).toBe(true);
    });

    it("leaves a deleted parent for the topic the dialog names, with no exam", async () => {
      await openTopic("Child");
      await remove("Parent");
      answers.topics = [topic(8, "Biology")];
      await confirm();
      expect(target.textContent).not.toContain("No topics yet");
    });

    it("stays on the open topic when one inside it is deleted, with no exam", async () => {
      await openTopic("Parent");
      await remove("Child");
      await confirm();
      expect(open()).toBe("Parent");
    });
  });

  it("is named when the window closes", async () => {
    mounted.push(mount(CloseDialog, { target }));
    await start();
    const event = { preventDefault: vi.fn() };
    void closeRequested(event);
    flushSync();
    expect(event.preventDefault).toHaveBeenCalled();
    expect(asked()).toContain("Close during the exam?");
    expect(asked()).toContain("Your exam answers will be lost.");
  });
});
