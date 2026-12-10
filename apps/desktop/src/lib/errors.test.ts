import { afterEach, describe, expect, it } from "vitest";
import rust from "../../../../crates/core/src/lib.rs?raw";
import { failure } from "./api";
import { TRANSLATED } from "./errors";
import { setLocale } from "./i18n.svelte";

afterEach(() => setLocale("en"));

describe("translated errors", () => {
  it("writes a known code in the active language, with its values", () => {
    const e = { message: "topic does not exist: math", details: ["maths"], code: "missing_topic", params: { path: "math" } };
    expect(failure(e).message).toBe("Topic does not exist: math");
    setLocale("pt-BR");
    expect(failure(e)).toMatchObject({ message: "O tópico não existe: math", details: ["maths"] });
  });

  it("shows the English message for a code it does not know, or none", () => {
    setLocale("es");
    expect(failure({ message: "no such exam", code: "rejected", params: {} }).message).toBe("no such exam");
    expect(failure({ message: "boom", code: "invented" }).message).toBe("boom");
    expect(failure({ message: "plain" }).message).toBe("plain");
    expect(failure({ message: "toString", code: "toString" }).message).toBe("toString");
  });

  it("ignores a parameter that is not text", () => {
    expect(failure({ message: "x", code: "file", params: { detail: { evil: 1 } } }).message).toBe("File error: {detail}");
  });

  it("lists every code the core can send", () => {
    const sent = [...rust.matchAll(/=> "([a-z_]+)",/g)].map((m) => m[1]);
    expect(sent.length).toBeGreaterThanOrEqual(8);
    // `rejected` carries free English text, so it is shown as it comes.
    expect(sent.filter((code) => code !== "rejected" && !(code in TRANSLATED))).toEqual([]);
  });
});
