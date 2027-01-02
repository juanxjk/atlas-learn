// @vitest-environment jsdom
import { mount, unmount } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "$lib/i18n.svelte";
import ProfileScreen from "$lib/profiles/ProfileScreen.svelte";
import { profiles } from "$lib/profiles/profiles.svelte";

vi.mock("$lib/api", async (original) => ({
  ...(await original<typeof import("$lib/api")>()),
  foldersApi: {},
  profilesApi: {
    stats: async () => [
      { id: "a", figures: null, available: true, newer: true },
      { id: "b", figures: null, available: true, development: true },
    ],
  },
}));

const mounted: ReturnType<typeof mount>[] = [];
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
  profiles.list = null;
});

describe("a profile that cannot be opened here", () => {
  it("says so on its card instead of looking damaged", async () => {
    profiles.list = {
      active: null,
      default: "a",
      root: "/x",
      warning: null,
      profiles: [
        { id: "a", name: "Ana", folder: null, location: "/x" },
        { id: "b", name: "Bo", folder: null, location: "/y" },
      ],
    };
    const target = document.body.appendChild(document.createElement("div"));
    mounted.push(mount(ProfileScreen, { target }));
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(target.textContent).toContain(t("rejected.profileNewer"));
    expect(target.textContent).toContain(t("rejected.profileDevelopment"));
    expect(target.textContent).not.toContain(t("profile.unreadable"));
  });
});
