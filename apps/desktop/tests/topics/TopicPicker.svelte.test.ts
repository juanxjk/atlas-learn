// @vitest-environment jsdom
import { flushSync, mount, tick, unmount } from "svelte";
import { afterEach, describe, expect, it } from "vitest";
import { MAX_DEPTH, newTopic } from "$lib/topics/newTopic";
import TopicPicker from "$lib/topics/TopicPicker.svelte";
import type { TopicPath } from "$lib/topics/tree";

const TOPICS: TopicPath[] = [
  { id: 1, names: ["Math"] },
  { id: 2, names: ["Math", "Cálculo"] },
  { id: 3, names: ["A/B"] },
];
const mounted: ReturnType<typeof mount>[] = [];
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

function show(topics = TOPICS) {
  const target = document.body.appendChild(document.createElement("div"));
  mounted.push(mount(TopicPicker, { target, props: { topics, label: "Topic", none: "None", allowNew: true } }));
  flushSync();
  const button = target.querySelector("button")!;
  const options = () =>
    [...target.querySelectorAll("[role=option]")].map((o) => o.textContent!.replace("✓", "").trim());
  const open = async () => {
    button.click();
    await tick();
    flushSync();
    return target.querySelector("input")!;
  };
  const key = async (name: string) => {
    target
      .querySelector("input")!
      .dispatchEvent(new KeyboardEvent("keydown", { key: name, bubbles: true, cancelable: true }));
    await tick();
    flushSync();
  };
  const type = (value: string) => {
    const input = target.querySelector("input")!;
    input.value = value;
    input.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
  };
  const selected = () => target.querySelector("[aria-selected=true]")!.textContent!.replace("✓", "").trim();
  return { target, button, options, open, key, type, selected };
}

describe("topic picker", () => {
  it("lists none, every topic and a new one, and filters without accents", async () => {
    const { options, open, type } = show();
    const input = await open();
    expect(document.activeElement).toBe(input);
    expect(options()).toEqual(["None", "Math", "Math › Cálculo", "A/B", "New topic…"]);
    type("calculo");
    expect(options()).toEqual(["Math › Cálculo", "New topic…"]);
  });

  it("moves with the arrows, Home and End, and chooses with Enter", async () => {
    const { button, open, key, selected, target } = show();
    await open();
    await key("ArrowDown");
    expect(selected()).toBe("Math");
    await key("End");
    expect(selected()).toBe("New topic…");
    await key("Home");
    expect(selected()).toBe("None");
    await key("ArrowDown");
    await key("ArrowDown");
    await key("Enter");
    expect(target.querySelector("[role=listbox]")).toBeNull();
    expect(button.textContent).toContain("Math › Cálculo");
    expect(document.activeElement).toBe(button);
  });

  it("closes only the list on Escape and gives the focus back", async () => {
    const { button, open, key, target } = show();
    let heard = 0;
    const listen = () => heard++;
    window.addEventListener("keydown", listen);
    await open();
    await key("Escape");
    window.removeEventListener("keydown", listen);
    expect(target.querySelector("[role=listbox]")).toBeNull();
    expect(document.activeElement).toBe(button);
    expect(heard).toBe(0);
  });

  it("works with no topics and with many", async () => {
    const none = show([]);
    await none.open();
    expect(none.options()).toEqual(["None", "New topic…"]);
    const many = show(Array.from({ length: 500 }, (_, i) => ({ id: i + 1, names: [`T${i}`] })));
    await many.open();
    await many.key("End");
    expect(many.options()).toHaveLength(502);
  });
});

describe("a new topic", () => {
  it("keeps names whole and reuses a sibling that differs only in case or accent form", () => {
    expect(newTopic(TOPICS, ["Math"], "  C > D ")).toEqual(["Math", "C > D"]);
    expect(newTopic(TOPICS, ["Math"], "CA\u0301LCULO")).toEqual(["Math", "Cálculo"]);
    expect(newTopic(TOPICS, [], "math")).toEqual(["Math"]);
    expect(newTopic(TOPICS, ["Math"], "Calculo")).toEqual(["Math", "Calculo"]);
    expect(newTopic(TOPICS, [], "  ")).toBeNull();
  });

  it("fits in the last level and no deeper", () => {
    const deep = Array.from({ length: MAX_DEPTH - 1 }, (_, i) => `t${i}`);
    expect(newTopic([], deep, "x")).toHaveLength(MAX_DEPTH);
    expect(newTopic([], [...deep, "y"], "x")).toBe("deep");
  });
});
