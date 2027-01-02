// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { sanitizeSvg } from "$lib/drawings/excalidraw/preview";

const show = (svg: string) => {
  const box = document.createElement("div");
  box.innerHTML = sanitizeSvg(svg);
  return box;
};

describe("sanitizeSvg", () => {
  it("keeps drawn shapes and text", () => {
    const box = show(
      '<svg viewBox="0 0 10 10"><g><rect x="1" y="1" width="5" height="5" fill="#000"/><text x="1" y="9">Hi</text></g></svg>',
    );
    expect(box.querySelector("rect")).not.toBeNull();
    expect(box.querySelector("text")?.textContent).toBe("Hi");
  });

  it("removes scripts, handlers, embedded pages and styles", () => {
    const box = show(
      `<svg onload="alert(1)"><script>alert(1)</script><rect onclick="alert(1)" width="1" height="1" style="background:url(http://x)"/>
       <foreignObject><iframe src="http://x"></iframe><img src=x onerror=alert(1)></foreignObject>
       <style>@import url(http://x);</style><a href="javascript:alert(1)"><text>x</text></a></svg>`,
    );
    expect(box.querySelector("script, foreignObject, iframe, img, style, a")).toBeNull();
    expect(box.innerHTML).not.toMatch(/onload|onclick|onerror|javascript:|http:/);
  });

  it("keeps no outside references", () => {
    const box = show(
      `<svg><defs><path id="p" d="M0 0"/></defs><use href="#p"/><use href="http://x/y.svg#p"/>
       <use xlink:href="data:image/svg+xml,<svg onload=alert(1)>"/><use href="javascript:alert(1)"/></svg>`,
    );
    expect(box.querySelector("use")).toBeNull();
    expect(box.innerHTML).not.toMatch(/http:|data:|javascript:/);
  });

  it("prefixes ids and names and keeps internal references pointing at them", () => {
    const box = show(
      `<svg><defs><mask id="mask-a"><rect width="1" height="1"/></mask><clipPath id="frame"><rect width="1" height="1"/></clipPath>
       <path id="p" d="M0 0"/></defs><g mask="url(#mask-a)"><path d="M0 0"/></g><g clip-path="url(#frame)"><rect width="1" height="1"/></g>
       <text name="location">x</text></svg>`,
    );
    // Changed with per-preview prefixes: ids are `user-content-<n>-…` with `n` new for each
    // preview, so the test checks that each reference finds its target rather than exact names.
    const mask = box.querySelector("mask")!;
    const clip = box.querySelector("clipPath")!;
    expect(mask.id).toMatch(/^user-content-\d+-mask-a$/);
    expect(clip.id).toMatch(/^user-content-\d+-frame$/);
    expect(box.querySelector("[mask]")?.getAttribute("mask")).toBe(`url(#${mask.id})`);
    expect(box.querySelector("[clip-path]")?.getAttribute("clip-path")).toBe(`url(#${clip.id})`);
    expect(box.querySelector("path")?.id).toMatch(/^user-content-\d+-p$/);
    expect(box.querySelector("#mask-a, #frame, #p, [name=location]")).toBeNull();
  });

  it("keeps two previews of the same scene apart", () => {
    const scene = `<svg><defs><mask id="m"><rect width="1" height="1"/></mask></defs>
       <g mask="url(#m)"><path d="M0 0"/></g></svg>`;
    const page = document.createElement("div");
    const first = show(scene);
    const second = show(scene);
    page.append(first, second);
    const [a, b] = [first.querySelector("mask")!.id, second.querySelector("mask")!.id];
    expect(a).not.toBe(b);
    expect(page.querySelectorAll(`[id="${a}"]`)).toHaveLength(1);
    expect(second.querySelector("[mask]")?.getAttribute("mask")).toBe(`url(#${b})`);
  });

  it("does not let a crafted id or reference reach another preview", () => {
    const first = show('<svg><defs><mask id="m"><rect width="1" height="1"/></mask></defs></svg>');
    const target = first.querySelector("mask")!.id;
    // The second picture names the first one's mask directly, and also tries to take its id.
    const second = show(
      `<svg><mask id="${target}"><rect width="1" height="1"/></mask><g mask="url(#${target})"/>
       <g clip-path="url('#${target}')"/><g fill="url(http://x/#a)"/></svg>`,
    );
    const page = document.createElement("div");
    page.append(first, second);
    expect(page.querySelectorAll(`[id="${target}"]`)).toHaveLength(1);
    expect(first.querySelector(`[id="${target}"]`)).not.toBeNull();
    for (const [selector, name] of [
      ["[mask]", "mask"],
      ["[clip-path]", "clip-path"],
    ]) {
      const value = second.querySelector(selector)?.getAttribute(name) ?? "";
      expect(value, selector).toMatch(/^url\(#user-content-\d+-/);
      expect(value, selector).not.toContain(`#${target})`);
    }
    expect(second.innerHTML).not.toContain("http:");
  });

  it("removes embedded images", () => {
    const box = show('<svg><image href="data:image/png;base64,AAAA" width="1" height="1"/></svg>');
    expect(box.querySelector("image")).toBeNull();
  });
});
