// @vitest-environment jsdom
import { mount, unmount } from "svelte";
import { describe, expect, it } from "vitest";
import TagList from "$lib/ui/TagList.svelte";

describe("tag list", () => {
  it("shows repeated tags without failing", () => {
    const target = document.body.appendChild(document.createElement("div"));
    const m = mount(TagList, { target, props: { tags: ["a", "a", "b"] } });
    expect([...target.querySelectorAll("span span")].map((e) => e.textContent)).toEqual(["a", "a", "b"]);
    unmount(m);
  });

  it("shows tag text as text, never as markup", () => {
    const target = document.body.appendChild(document.createElement("div"));
    const m = mount(TagList, { target, props: { tags: ["<img src=x onerror=alert(1)>"] } });
    expect(target.querySelector("img")).toBeNull();
    expect(target.textContent).toContain("<img");
    unmount(m);
  });

  it("renders nothing without tags", () => {
    const target = document.body.appendChild(document.createElement("div"));
    const m = mount(TagList, { target, props: { tags: [] } });
    expect(target.textContent).toBe("");
    unmount(m);
  });
});
