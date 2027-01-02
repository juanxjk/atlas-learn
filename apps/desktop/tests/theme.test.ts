// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import boot from "../public/theme.js?raw";
import app from "../src/app.css?raw";
import css from "../src/themes.css?raw";
import { chooseTheme, currentTheme, KEY, parseTheme, THEMES } from "$lib/theme";

type Tokens = Record<string, string>;

/** The token blocks, by data-theme value ("" is the shared one). */
const blocks = new Map<string, Tokens>(
  [...css.matchAll(/:root(?:\[data-theme="(\w+)"\])?\s*\{([^}]*)\}/g)].map((block) => [
    block[1] ?? "",
    Object.fromEntries([...block[2].matchAll(/([\w-]+):\s*([^;]+);/g)].map((d) => [d[1], d[2].trim()])),
  ]),
);

/** Resolves one theme to plain colors, as the browser would with this system setting. */
function palette(theme: string, system: "light" | "dark"): (name: string) => number[] {
  const tokens = { ...blocks.get(""), ...blocks.get(theme) };
  const scheme = tokens["color-scheme"] === "light dark" ? system : tokens["color-scheme"];
  const color = (value: string): number[] => {
    const alias = /^var\((--[\w-]+)\)$/.exec(value);
    if (alias) return color(tokens[alias[1]]);
    const pair = /^light-dark\((#\w{6}), (#\w{6})\)$/.exec(value);
    if (pair) return color(pair[scheme === "light" ? 1 : 2]);
    if (!/^#[0-9a-f]{6}$/i.test(value)) throw new Error(`not a color: ${value}`);
    return [1, 3, 5].map((at) => parseInt(value.slice(at, at + 2), 16));
  };
  return (name) => color(tokens[name]);
}

function contrast(a: number[], b: number[]): number {
  const light = (rgb: number[]) => {
    const [r, g, blue] = rgb.map((c) => (c / 255 <= 0.04045 ? c / 255 / 12.92 : ((c / 255 + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r + 0.7152 * g + 0.0722 * blue;
  };
  const [high, low] = [light(a), light(b)].sort((x, y) => y - x);
  return (high + 0.05) / (low + 0.05);
}

const cases = [
  ["", "light"],
  ["", "dark"],
  ["light", "dark"],
  ["dark", "light"],
  ["mono", "light"],
  ["developer", "dark"],
  ["colorful", "dark"],
] as const;

const TEXTS = ["--text", "--muted", "--accent", "--good", "--bad", "--tok-keyword", "--tok-string", "--tok-number"];

describe("theme colors", () => {
  it("measures contrast as WCAG does", () => {
    expect(contrast([0, 0, 0], [255, 255, 255])).toBeCloseTo(21);
    expect(contrast([119, 119, 119], [255, 255, 255])).toBeCloseTo(4.48, 2);
  });

  it.each(cases)("keeps text at WCAG AA in theme '%s' on a %s system", (theme, system) => {
    const color = palette(theme, system);
    const low: string[] = [];
    const check = (text: string, ground: string, ratio: number) => {
      if (ratio < 4.5) low.push(`${text} on ${ground}: ${ratio.toFixed(2)}`);
    };
    for (const ground of ["--bg", "--panel", "--side"]) {
      for (const text of TEXTS) check(text, ground, contrast(color(text), color(ground)));
    }
    check("--on-primary", "--primary", contrast(color("--on-primary"), color("--primary")));
    // Selected text in the editors: 30% of the accent over the editor background (app.css).
    const selection = color("--accent").map((c, i) => c * 0.3 + color("--bg")[i] * 0.7);
    check("--text", "selection", contrast(color("--text"), selection));
    expect(low).toEqual([]);
  });

  it.each(cases)("keeps the current transcript line readable in theme '%s' on a %s system", (theme, system) => {
    // The line and its time are in the text color, over a tint of the accent (app.css).
    const rules = app.replace(/\s+/g, " ");
    expect(rules).toMatch(
      /\.tl\[aria-current="true"\] \{ background: color-mix\(in srgb, var\(--accent\) 22%, transparent\); border-inline-start-color: var\(--accent\); font-weight: 600; \}/,
    );
    expect(rules).toContain('.tl[aria-current="true"] .tl-time { color: var(--text); }');
    expect(app).toContain("border-inline-start: 3px solid transparent");
    const color = palette(theme, system);
    for (const ground of ["--bg", "--panel"]) {
      const tint = color("--accent").map((c, i) => c * 0.22 + color(ground)[i] * 0.78);
      expect(contrast(color("--text"), tint), ground).toBeGreaterThanOrEqual(4.5);
    }
  });

  it.each(cases)("keeps tags readable in theme '%s' on a %s system", (theme, system) => {
    // `tag-pill` in tailwind.css: muted on a card, the text color in the tag field, over 6% of the text color. Its value is
    // repeated here, because the Tailwind plugin empties that file for a raw import.
    const color = palette(theme, system);
    for (const ground of ["--bg", "--panel"]) {
      const tint = color("--text").map((c, i) => c * 0.06 + color(ground)[i] * 0.94);
      for (const text of ["--muted", "--text"])
        expect(contrast(color(text), tint), `${text} on ${ground}`).toBeGreaterThanOrEqual(4.5);
    }
  });

  it("fixes the color scheme of every named theme", () => {
    for (const [theme, tokens] of blocks) if (theme) expect(["light", "dark"]).toContain(tokens["color-scheme"]);
  });
});

describe("the chosen theme", () => {
  const shown = () => document.documentElement.dataset.theme;
  /** What the app does when it starts again. */
  const restart = () => {
    delete document.documentElement.dataset.theme;
    new Function(boot)();
  };
  beforeEach(() => {
    localStorage.clear();
    delete document.documentElement.dataset.theme;
  });

  it("follows the system until one is chosen", () => {
    restart();
    expect(shown()).toBeUndefined();
    expect(currentTheme()).toBe("system");
  });

  it("is shown again at the next start", () => {
    for (const { id } of THEMES) {
      chooseTheme(id);
      restart();
      expect(currentTheme(), id).toBe(id);
      expect(localStorage.getItem(KEY), id).toBe(id === "system" ? null : id);
    }
  });

  it("treats anything unknown as the system setting", () => {
    for (const value of [null, undefined, "", "Dark", "solarized", 3]) expect(parseTheme(value)).toBe("system");
    localStorage.setItem(KEY, "solarized");
    restart();
    expect(currentTheme()).toBe("system");
  });

  it("gives the window the same light or dark look as the page", () => {
    for (const { id, scheme } of THEMES) if (id !== "system") expect(blocks.get(id)?.["color-scheme"], id).toBe(scheme);
  });

  it("has colors for every choice and no more", () => {
    const named = THEMES.map((theme) => theme.id).filter((id) => id !== "system");
    expect([...blocks.keys()].filter(Boolean)).toEqual(named);
  });
});
