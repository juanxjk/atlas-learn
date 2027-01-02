// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { foldersApi, profilesApi } from "$lib/api";
import { t } from "$lib/i18n.svelte";
import ProfileScreen from "$lib/profiles/ProfileScreen.svelte";

let shown: Record<string, unknown> | undefined;

beforeEach(() => {
  HTMLDialogElement.prototype.showModal ??= function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
  vi.spyOn(profilesApi, "stats").mockResolvedValue([]);
  vi.spyOn(profilesApi, "list").mockResolvedValue({
    active: null,
    default: "",
    root: "",
    profiles: [],
    warning: null,
  });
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
const dialog = () => document.querySelector("dialog");

async function openFolder(folder: string | null) {
  vi.spyOn(foldersApi, "pick").mockResolvedValue(folder);
  shown = mount(ProfileScreen, { target: document.body });
  button(t("profile.openFolder")).click();
  await settle();
}

describe("adding an existing profile folder", () => {
  it("warns first, with the focus away from adding, and adds once", async () => {
    const add = vi.spyOn(profilesApi, "addFolder").mockResolvedValue("new");
    await openFolder("/x/<img src=y>");
    expect(dialog()!.textContent).toContain(t("profile.codeWarning"));
    expect(dialog()!.querySelector("code")!.textContent).toBe("/x/<img src=y>");
    expect(dialog()!.querySelector("img")).toBeNull();
    expect(document.activeElement).toBe(button(t("common.cancel")));
    expect(add).not.toHaveBeenCalled();

    const confirm = button(t("profile.addFolder"));
    confirm.click();
    confirm.click();
    await settle();
    expect(add.mock.calls).toEqual([["/x/<img src=y>"]]);
    expect(profilesApi.list).toHaveBeenCalled();
    expect(dialog()).toBeNull();
  });

  it("adds nothing when cancelled, and returns the focus", async () => {
    const add = vi.spyOn(profilesApi, "addFolder").mockResolvedValue("new");
    await openFolder("/x");
    button(t("common.cancel")).click();
    await settle();
    expect(add).not.toHaveBeenCalled();
    expect(dialog()).toBeNull();
    expect(document.activeElement).toBe(button(t("profile.openFolder")));
  });

  it("asks nothing when no folder was picked", async () => {
    const add = vi.spyOn(profilesApi, "addFolder").mockResolvedValue("new");
    await openFolder(null);
    expect(dialog()).toBeNull();
    expect(add).not.toHaveBeenCalled();
  });

  it("shows a refusal in the dialog", async () => {
    vi.spyOn(profilesApi, "addFolder").mockRejectedValue({ message: "no profile here" });
    await openFolder("/x");
    button(t("profile.addFolder")).click();
    await settle();
    expect(dialog()!.querySelector('[role="alert"]')!.textContent).toContain("no profile here");
    expect(document.activeElement).toBe(button(t("common.cancel")));
  });

  it("cannot be left with Escape while adding", async () => {
    vi.spyOn(profilesApi, "addFolder").mockReturnValue(new Promise(() => {}));
    await openFolder("/x");
    const escape = () => {
      const event = new Event("cancel", { cancelable: true });
      dialog()!.dispatchEvent(event);
      return event.defaultPrevented;
    };
    expect(escape()).toBe(false);
    button(t("profile.addFolder")).click();
    flushSync();
    expect(escape()).toBe(true);
    expect(button(t("common.cancel")).disabled).toBe(true);
  });
});
