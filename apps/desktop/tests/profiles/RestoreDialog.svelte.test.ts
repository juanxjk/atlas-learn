// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { backupsApi, profilesApi, type BackupPreview } from "$lib/api";
import BackupDialog from "$lib/profiles/BackupDialog.svelte";
import { backUp, backups, cancelBackUp } from "$lib/profiles/backups.svelte";
import RestoreDialog from "$lib/profiles/RestoreDialog.svelte";

const found: BackupPreview = {
  token: "t1",
  name: "<img src=x onerror=1>",
  made_at: null,
  app: null,
  figures: { topics: 1, notes: 2, cards: 0, questions: 0, challenges: 0, code: 0, drawings: 0, last_studied: null },
  files_missing: false,
  broken_references: false,
};

let shown: Record<string, unknown> | undefined;

beforeEach(() => {
  HTMLDialogElement.prototype.showModal ??= function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
});

afterEach(() => {
  if (shown) unmount(shown);
  shown = undefined;
  document.body.innerHTML = "";
  vi.restoreAllMocks();
});

const settle = async () => {
  for (let i = 0; i < 5; i++) await new Promise((done) => setTimeout(done));
  flushSync();
};
const button = (text: string) => [...document.querySelectorAll("button")].find((b) => b.textContent!.trim() === text)!;

describe("restoring a backup", () => {
  it("puts the focus on what was found, shows its name as text, and restores once", async () => {
    vi.spyOn(backupsApi, "restorePreview").mockResolvedValue(found);
    const restore = vi.spyOn(backupsApi, "restore").mockResolvedValue({ id: "new", name: "Work (2)" });
    const cancel = vi.spyOn(backupsApi, "cancel").mockResolvedValue();
    vi.spyOn(profilesApi, "list").mockResolvedValue({
      active: null,
      default: "",
      root: "",
      profiles: [],
      warning: null,
    });
    const restored = vi.fn();
    shown = mount(RestoreDialog, { target: document.body, props: { close: () => {}, restored } });
    button("Choose a zip file…").click();
    await settle();
    const heading = document.querySelector("h4")!;
    expect(heading.textContent).toBe(found.name);
    expect(document.querySelector("img")).toBeNull();
    expect(document.activeElement).toBe(heading);
    expect(document.body.textContent).toContain("Notes: 2");
    button("Restore").click();
    button("Restore").click();
    await settle();
    expect(restore.mock.calls).toEqual([["t1"]]);
    expect(restored).toHaveBeenCalledOnce();
    expect(document.body.textContent).toContain("Work (2)");
    button("Close").click();
    expect(cancel).not.toHaveBeenCalled();
  });

  it("drops the checked copy when it is closed, and says why a choice was refused", async () => {
    vi.spyOn(backupsApi, "restorePreview").mockRejectedValue({
      message: "that folder is not a backup",
      code: "rejected",
    });
    const cancel = vi.spyOn(backupsApi, "cancel").mockResolvedValue();
    const close = vi.fn();
    shown = mount(RestoreDialog, { target: document.body, props: { close, restored: () => {} } });
    button("Choose a folder…").click();
    await settle();
    expect(document.querySelector('[role="alert"]')!.textContent).toBe("That folder is not a backup.");
    button("Cancel").click();
    expect(cancel).toHaveBeenCalledOnce();
    expect(close).toHaveBeenCalledOnce();
  });
});

describe("backing up", () => {
  it("offers a zip first and keeps the result for the profile", async () => {
    const made = vi.spyOn(backupsApi, "backUp").mockResolvedValue({ path: "/b/x.zip", figures: null });
    shown = mount(BackupDialog, { target: document.body, props: { id: "ana", name: "Ana", close: () => {} } });
    // The dialog is bound once the component has mounted.
    await settle();
    button("Choose where…").click();
    await settle();
    expect(made.mock.calls[0].slice(0, 2)).toEqual(["ana", "zip"]);
    expect(backups.of.ana).toMatchObject({ busy: false, cancelled: false, path: "/b/x.zip", error: "" });
  });

  it("says a cancelled backup was cancelled, and shows one that had already finished", async () => {
    let end = (_: { path: string; figures: null } | null) => {};
    vi.spyOn(backupsApi, "backUp").mockImplementation(() => new Promise((resolve) => (end = resolve)));
    const cancel = vi.spyOn(backupsApi, "cancelBackUp").mockResolvedValue();
    for (const [answer, shownAs] of [
      [null, { cancelled: true, path: null }],
      [
        { path: "/b/x.zip", figures: null },
        { cancelled: false, path: "/b/x.zip" },
      ],
    ] as const) {
      const done = backUp("bo", "zip");
      await cancelBackUp("bo");
      await cancelBackUp("bo");
      expect(backups.of.bo).toMatchObject({ busy: true, stopping: true });
      end(answer);
      await done;
      expect(backups.of.bo).toMatchObject({ busy: false, stopping: false, ...shownAs });
    }
    expect(cancel.mock.calls).toEqual([["bo"], ["bo"]]);
    // A folder dialog that is closed leaves nothing to say.
    const closed = backUp("bo", "zip");
    end(null);
    await closed;
    expect(backups.of.bo).toBeUndefined();
  });
});
