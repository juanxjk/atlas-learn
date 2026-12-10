// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { sanitizeSvg } from "./preview";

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
    expect(box.querySelector("mask")?.id).toBe("user-content-mask-a");
    expect(box.querySelector("clipPath")?.id).toBe("user-content-frame");
    expect(box.querySelector("[mask]")?.getAttribute("mask")).toBe("url(#user-content-mask-a)");
    expect(box.querySelector("[clip-path]")?.getAttribute("clip-path")).toBe("url(#user-content-frame)");
    expect(box.querySelector("path")?.id).toBe("user-content-p");
    expect(box.querySelector("#mask-a, #frame, #p, [name=location]")).toBeNull();
  });

  it("removes embedded images", () => {
    const box = show('<svg><image href="data:image/png;base64,AAAA" width="1" height="1"/></svg>');
    expect(box.querySelector("image")).toBeNull();
  });
});
