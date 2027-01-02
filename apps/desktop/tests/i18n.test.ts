import { describe, expect, it } from "vitest";
import { en } from "$lib/i18n/en";
import { es } from "$lib/i18n/es";
import { ptBR } from "$lib/i18n/pt-BR";
import { codeSpans, render, setLocale, t } from "$lib/i18n.svelte";

const holes = (text: string) => [...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();

describe("dictionaries", () => {
  for (const [name, words] of [
    ["pt-BR", ptBR],
    ["es", es],
  ] as const) {
    it(`${name} has every key and no extra`, () => {
      expect(Object.keys(words).sort()).toEqual(Object.keys(en).sort());
    });
    it(`${name} keeps the same {holes} as English`, () => {
      for (const key of Object.keys(en) as (keyof typeof en)[]) expect(holes(words[key]), key).toEqual(holes(en[key]));
    });
    it(`${name} has no empty text`, () => {
      for (const text of Object.values(words)) expect(text.trim()).not.toBe("");
    });
  }
});

describe("t", () => {
  it("follows the active language", () => {
    setLocale("pt-BR");
    expect(t("common.cancel")).toBe("Cancelar");
    setLocale("en");
    expect(t("common.cancel")).toBe("Cancel");
  });

  it("falls back to English, then to the key, never to nothing", () => {
    setLocale("es");
    // @ts-expect-error a key that no dictionary has
    expect(t("no.such.key")).toBe("no.such.key");
    setLocale("en");
  });
});

describe("render", () => {
  const english = { "cards.one": "{count} card", "cards.other": "{count} cards", hello: "Hello, {name}" };
  const spanish = {
    "cards.one": "{count} tarjeta",
    "cards.other": "{count} tarjetas",
    "cards.many": "{count} de tarjetas",
  };

  it("picks the plural form of the language", () => {
    expect(render(english, english, "en", "cards", { count: 1 })).toBe("1 card");
    expect(render(english, english, "en", "cards", { count: 0 })).toBe("0 cards");
    expect(render(spanish, english, "es", "cards", { count: 1 })).toBe("1 tarjeta");
    expect(render(spanish, english, "es", "cards", { count: 2 })).toBe("2 tarjetas");
    expect(render(spanish, english, "es", "cards", { count: 1_000_000 })).toBe("1000000 de tarjetas");
  });

  it("falls back to English for a missing text", () => {
    expect(render(spanish, english, "es", "hello", { name: "Ana" })).toBe("Hello, Ana");
  });

  it("keeps a parameter with HTML as plain text and leaves unknown holes alone", () => {
    const name = '<img src=x onerror="alert(1)">';
    expect(render(english, english, "en", "hello", { name })).toBe(`Hello, ${name}`);
    expect(render(english, english, "en", "hello", {})).toBe("Hello, {name}");
  });
});

describe("codeSpans", () => {
  it("marks the parts between backticks as code", () => {
    expect(codeSpans("A `[…]` is a list, `null` is `nil`.")).toEqual([
      { text: "A ", code: false },
      { text: "[…]", code: true },
      { text: " is a list, ", code: false },
      { text: "null", code: true },
      { text: " is ", code: false },
      { text: "nil", code: true },
      { text: ".", code: false },
    ]);
    expect(codeSpans("plain")).toEqual([{ text: "plain", code: false }]);
  });
});
