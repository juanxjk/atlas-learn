// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { render } from "./markdown";

const dom = (source: string) => {
  const box = document.createElement("div");
  box.innerHTML = render(source);
  return box;
};

describe("render", () => {
  it("never produces active or remote content", () => {
    const box = dom(
      '<img src=x onerror=alert(1)> <script>alert(1)</script> ![a](https://e.test/p.png) [b](javascript:alert(1)) $\\href{javascript:alert(1)}{c}$ <iframe src="https://e.test">',
    );
    expect(box.querySelector("img, script, iframe, a, [onerror], [href], [src]")).toBeNull();
  });

  it("renders formulas and Markdown", () => {
    expect(dom("Solve $x_1 + x_2$ **now**").querySelector(".katex")).not.toBeNull();
    expect(dom("$$\\frac{1}{2}$$").querySelector(".katex-display")).not.toBeNull();
    expect(dom("**now**").querySelector("strong")?.textContent).toBe("now");
  });

  it("renders formulas wherever they sit in a line", () => {
    for (const source of ["$-3$", "What is $x^3$?", "$x = \\frac{4}{3}$", "Solve $2x$ or $3x$."]) {
      const box = dom(source);
      expect(box.querySelectorAll(".katex").length, source).toBeGreaterThan(0);
      box.querySelectorAll(".katex").forEach((k) => k.remove());
      expect(box.textContent, source).not.toContain("$");
    }
  });

  it("leaves dollar signs in code alone", () => {
    expect(dom("`$PATH$`").querySelector("code")?.textContent).toBe("$PATH$");
  });

  it("cannot be made to hang or break by crafted formulas or nesting", () => {
    const big = "x".repeat(500);
    const calls = "\\a".repeat(900);
    const attacks = [
      `$\\def\\a{${big}}${calls}$`,
      `$$\\gdef\\a{${big}}${calls}$$`,
      `$\\newcommand{\\a}{${big}}${calls}$`,
      `$${"{".repeat(2000)}${"}".repeat(2000)}$`,
      `$${"\\sqrt{".repeat(900)}x${"}".repeat(900)}$`,
      `$${"x+".repeat(5000)}x$`,
      "> ".repeat(5000) + "deep",
    ];
    for (const source of attacks) {
      const started = performance.now();
      expect(() => render(source), source.slice(0, 40)).not.toThrow();
      expect(performance.now() - started, source.slice(0, 40)).toBeLessThan(1500);
    }
  });

  it("still renders ordinary formulas that look like macro names", () => {
    expect(dom("$\\lim_{x \\to 0} \\delta x$").querySelector(".katex")).not.toBeNull();
    expect(dom("$\\definitely$").textContent).toBeTruthy();
  });
});
