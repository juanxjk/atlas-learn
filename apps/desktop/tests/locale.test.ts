// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { chooseLocale, initLocale, i18n } from "$lib/i18n.svelte";
import { detectLocale, KEY, parseLocale } from "$lib/locale";

describe("detectLocale", () => {
  it("maps the system languages to ours", () => {
    expect(detectLocale(["pt-BR"])).toBe("pt-BR");
    expect(detectLocale(["pt-PT"])).toBe("pt-BR");
    expect(detectLocale(["es-MX"])).toBe("es");
    expect(detectLocale(["en-GB"])).toBe("en");
  });
  it("takes the first language we speak, and English otherwise", () => {
    expect(detectLocale(["fr-FR", "es-ES", "en"])).toBe("es");
    expect(detectLocale(["fr"])).toBe("en");
    expect(detectLocale([])).toBe("en");
  });
});

describe("parseLocale", () => {
  it("accepts only our ids", () => {
    expect(parseLocale("es")).toBe("es");
    expect(parseLocale("es-ES")).toBeNull();
    expect(parseLocale("<script>")).toBeNull();
    expect(parseLocale(null)).toBeNull();
  });
});

describe("the choice", () => {
  beforeEach(() => localStorage.clear());

  it("is remembered, shown on the page and can return to the system", () => {
    chooseLocale("es");
    expect(localStorage.getItem(KEY)).toBe("es");
    expect(document.documentElement.lang).toBe("es");
    initLocale();
    expect(i18n.locale).toBe("es");
    chooseLocale(null);
    expect(localStorage.getItem(KEY)).toBeNull();
    expect(i18n.choice).toBeNull();
  });

  it("ignores a stored value that is not a language of ours", () => {
    localStorage.setItem(KEY, "klingon");
    initLocale();
    expect(i18n.choice).toBeNull();
  });
});
