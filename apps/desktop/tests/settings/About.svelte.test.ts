// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import About from "$lib/settings/About.svelte";

const appVersion = vi.hoisted(() => vi.fn<() => Promise<string>>());
vi.mock("$lib/api", async (original) => ({ ...(await original<typeof import("$lib/api")>()), appVersion }));

let mounted: ReturnType<typeof mount> | undefined;

/** The About tab once the version has been read (or has failed to be). */
async function open() {
  mounted = mount(About, { target: document.body });
  await new Promise((resolve) => setTimeout(resolve, 10));
  flushSync();
  return document.body.textContent ?? "";
}

afterEach(() => {
  if (mounted) unmount(mounted);
  document.body.innerHTML = "";
});

describe("the About stage notice", () => {
  it("says beta on a release version", async () => {
    appVersion.mockResolvedValue("0.1.0");
    const text = await open();
    expect(text).toContain("Beta.");
    expect(text).not.toContain("Alpha");
  });

  it("says alpha on a development build", async () => {
    appVersion.mockResolvedValue("0.1.0+abc1234");
    const text = await open();
    expect(text).toContain("Alpha: development build.");
    expect(text).not.toContain("Beta.");
  });

  it("says neither when the version cannot be read", async () => {
    appVersion.mockRejectedValue(new Error("no backend"));
    const text = await open();
    expect(text).toContain("unavailable");
    expect(text).not.toContain("Alpha");
    expect(text).not.toContain("Beta.");
  });
});
