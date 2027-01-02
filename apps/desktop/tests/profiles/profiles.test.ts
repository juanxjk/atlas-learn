import { beforeEach, describe, expect, it, vi } from "vitest";
import { createProfile, profiles, switchProfile } from "$lib/profiles/profiles.svelte";
import { treeUi } from "$lib/topics/tree-ui.svelte";
import { discard, unsaved } from "$lib/unsaved.svelte";

const backend = vi.hoisted(() => ({
  active: "default",
  calls: [] as string[],
  refuse: "",
}));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: async (command: string, args: { id?: string } = {}) => {
    backend.calls.push(command);
    if (command === backend.refuse) throw { message: "refused", details: [] };
    if (command === "switch_profile") backend.active = args.id!;
    if (command === "create_profile") return "new";
    if (command === "profiles") return { active: backend.active, profiles: [], warning: null };
  },
}));

const settled = () => vi.waitFor(() => expect(profiles.switching).toBe(false));

describe("switching profiles", () => {
  beforeEach(() => {
    Object.assign(backend, { active: "default", calls: [], refuse: "" });
    Object.assign(profiles, { list: { active: "default", profiles: [], warning: null }, switching: false, error: "" });
    Object.assign(unsaved, { dirty: false, pending: null });
  });

  it("hides the workspace at once and closes sidebar inputs", async () => {
    treeUi.input = { id: 1, kind: "rename" };
    switchProfile("ana");
    expect(profiles.switching).toBe(true);
    expect(treeUi.input).toBeNull();
    await settled();
    expect(profiles.list?.active).toBe("ana");
  });

  it("waits for the user to discard unsaved changes", async () => {
    unsaved.dirty = true;
    switchProfile("ana");
    expect(profiles.switching).toBe(false);
    expect(backend.calls).toEqual([]);
    discard();
    await settled();
    expect(profiles.list?.active).toBe("ana");
  });

  it("does nothing for the profile already open", () => {
    unsaved.dirty = true;
    switchProfile("default");
    expect(unsaved.pending).toBeNull();
    expect(backend.calls).toEqual([]);
  });

  it("stays on the old profile and says why when the switch fails", async () => {
    backend.refuse = "switch_profile";
    switchProfile("ana");
    await settled();
    expect(profiles.list?.active).toBe("default");
    expect(profiles.error).toBe("refused");
  });

  it("creates without leaving unsaved changes behind", async () => {
    unsaved.dirty = true;
    await createProfile("Ana");
    expect(backend.calls).toEqual(["create_profile", "profiles"]);
    expect(unsaved.pending).not.toBeNull();
  });

  it("does not switch when the name is refused", async () => {
    backend.refuse = "create_profile";
    await expect(createProfile("Ana")).rejects.toMatchObject({ message: "refused" });
    expect(backend.calls).toEqual(["create_profile"]);
  });
});
