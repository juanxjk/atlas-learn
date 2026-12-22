// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import capabilities from "../../src-tauri/capabilities/default.json";
import CloseDialog from "./CloseDialog.svelte";
import { closeRequested, closing } from "./closeGuard.svelte";
import { unsaved } from "./unsaved.svelte";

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
  Object.assign(unsaved, { dirty: false, pending: null });
  Object.assign(closing, { asked: false, error: "" });
  target = document.body.appendChild(document.createElement("div"));
  mounted = mount(CloseDialog, { target });
});

afterEach(() => {
  unmount(mounted);
  target.remove();
});

function close() {
  const event = { preventDefault: vi.fn() };
  closeRequested(event);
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

  it("asks when an editor holds unsaved text, with the focus on Keep editing", () => {
    unsaved.dirty = true;
    expect(close()).toHaveBeenCalled();
    expect(document.activeElement).toBe(target.querySelector("[data-keep]"));
    expect(destroy).not.toHaveBeenCalled();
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
    expect(capabilities.permissions).toEqual(["core:default", "core:window:allow-destroy", "core:window:allow-set-theme"]);
    expect(capabilities).not.toHaveProperty("remote");
  });
});
