// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import capabilities from "../../src-tauri/capabilities/default.json";
import CloseDialog from "$lib/shell/CloseDialog.svelte";
import { closeRequested, closing } from "$lib/closeGuard.svelte";
import { draftKey, drafts, dropDraft } from "$lib/drafts.svelte";
import { scratch, STARTER } from "$lib/scratch.svelte";
import { unsaved } from "$lib/unsaved.svelte";

const destroy = vi.hoisted(() => vi.fn(async () => {}));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ destroy }) }));

let target: HTMLElement;
let mounted: Record<string, unknown>;

beforeAll(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
  };
});

beforeEach(() => {
  destroy.mockReset();
  Object.assign(unsaved, { dirty: false, pasted: false, importing: false, exam: false, pending: null });
  Object.assign(closing, { asked: false, error: "" });
  Object.assign(scratch, { language: "lua", source: { ...STARTER }, clean: { ...STARTER } });
  Object.assign(drafts, { source: {}, starter: {} });
  target = document.body.appendChild(document.createElement("div"));
  mounted = mount(CloseDialog, { target });
});

afterEach(() => {
  unmount(mounted);
  target.remove();
});

function close() {
  const event = { preventDefault: vi.fn() };
  void closeRequested(event);
  flushSync();
  return event.preventDefault;
}
const press = (selector: string) => {
  target.querySelector<HTMLButtonElement>(selector)!.click();
  flushSync();
};
const dialog = () => target.querySelector("dialog");

describe("closing the window", () => {
  it("goes through without a question when nothing would be lost", () => {
    expect(close()).not.toHaveBeenCalled();
    expect(dialog()).toBeNull();
  });

  it("does not say the text is simply lost while an import runs, even with an empty box", () => {
    for (const pasted of [true, false]) {
      Object.assign(unsaved, { importing: true, pasted });
      Object.assign(closing, { asked: false });
      flushSync();
      expect(close()).toHaveBeenCalled();
      expect(dialog()!.textContent).toContain("may or may not finish");
      expect(dialog()!.textContent).not.toContain("pasted import text will be lost");
    }
  });

  it("asks when an editor holds unsaved text, with the focus on Keep editing", () => {
    unsaved.dirty = true;
    expect(close()).toHaveBeenCalled();
    expect(document.activeElement).toBe(target.querySelector("[data-keep]"));
    expect(destroy).not.toHaveBeenCalled();
  });

  it("names pasted import text as its own loss", () => {
    unsaved.pasted = true;
    expect(close()).toHaveBeenCalled();
    expect(dialog()!.textContent).toContain("pasted import text");
    expect(dialog()!.textContent).not.toContain("open editor");
  });

  it("keeps the text on Keep editing and on Escape, and asks again", () => {
    unsaved.dirty = true;
    close();
    press("[data-keep]");
    expect(dialog()).toBeNull();
    close();
    dialog()!.dispatchEvent(new Event("cancel", { cancelable: true }));
    flushSync();
    expect(dialog()).toBeNull();
    close();
    expect(dialog()).not.toBeNull();
    expect(unsaved.dirty).toBe(true);
    expect(destroy).not.toHaveBeenCalled();
  });

  it("gives the focus back to where the reader was typing", async () => {
    const field = document.body.appendChild(document.createElement("textarea"));
    field.focus();
    unsaved.dirty = true;
    close();
    press("[data-keep]");
    await Promise.resolve();
    expect(document.activeElement).toBe(field);
    field.remove();
  });

  it("asks once however often close is pressed, and closes once", () => {
    unsaved.dirty = true;
    unsaved.pending = () => {};
    close();
    close();
    expect(target.querySelectorAll("dialog")).toHaveLength(1);
    press("[data-close]");
    expect(destroy).toHaveBeenCalledTimes(1);
  });

  it("stays guarded and says why when the window cannot be closed", async () => {
    destroy.mockRejectedValueOnce("denied");
    unsaved.dirty = true;
    close();
    press("[data-close]");
    await vi.waitFor(() => expect(closing.error).toBe("denied"));
    flushSync();
    expect(dialog()!.textContent).toContain("denied");
    expect(unsaved.dirty).toBe(true);
  });

  it("drops the question once a save finishes under it", () => {
    unsaved.dirty = true;
    close();
    unsaved.dirty = false;
    flushSync();
    expect(dialog()).toBeNull();
    expect(closing.asked).toBe(false);
  });

  it("has the permission it needs to close, and no other new one", () => {
    expect(capabilities.permissions).toEqual([
      "core:default",
      "core:window:allow-destroy",
      "core:window:allow-set-theme",
    ]);
    expect(capabilities).not.toHaveProperty("remote");
  });
});

describe("closing with text held only in memory", () => {
  it("does not ask about a starter, blank text or CRLF copies of it", () => {
    scratch.source.lua = STARTER.lua.replaceAll("\n", "\r\n");
    scratch.source.javascript = "  \n";
    Object.assign(drafts, { source: { "p:1:1:lua": "start\r\n" }, starter: { "p:1:1:lua": "start\n" } });
    expect(close()).not.toHaveBeenCalled();
  });

  it("names the Scratchpad when either language was changed, and leaves other screens free to move", () => {
    scratch.source.javascript = "mine()";
    expect(close()).toHaveBeenCalled();
    expect(dialog()!.textContent).toContain("Scratchpad");
    expect(unsaved.dirty).toBe(false);
  });

  it("does not ask about text that can be had again, until it is edited", () => {
    scratch.source.lua = scratch.clean.lua = "print(1)";
    expect(close()).not.toHaveBeenCalled();
    scratch.source.lua = "print(2)";
    expect(close()).toHaveBeenCalled();
  });

  it("asks about an edited solution of any profile, and no more once it is dropped", () => {
    const [p, q] = [draftKey("p", 1, 1, "lua", "start"), draftKey("q", 1, 1, "lua", "start")];
    Object.assign(drafts, { source: { [p]: "mine", [q]: "start" }, starter: { [p]: "start", [q]: "start" } });
    expect(close()).toHaveBeenCalled();
    expect(dialog()!.textContent).toContain("challenge");
    press("[data-keep]");
    dropDraft(p);
    expect(close()).not.toHaveBeenCalled();
  });
});

describe("the close guard's failure paths", () => {
  it("still shows the question when the check itself fails", () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    drafts.source = new Proxy({} as Record<string, string>, {
      ownKeys: () => {
        throw new Error("broken");
      },
    });
    expect(close()).toHaveBeenCalled();
    expect(dialog()).not.toBeNull();
    vi.restoreAllMocks();
  });
});
