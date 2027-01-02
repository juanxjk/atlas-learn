// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import NewTopicForm from "$lib/topics/NewTopicForm.svelte";

const mounted: ReturnType<typeof mount>[] = [];
const settle = () => new Promise((resolve) => setTimeout(resolve, 10));
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

function show(save = vi.fn(async (_name: string) => {}), cancel = vi.fn()) {
  const target = document.body.appendChild(document.createElement("div"));
  mounted.push(mount(NewTopicForm, { target, props: { label: "New topic", save, cancel } }));
  flushSync();
  const input = target.querySelector("input")!;
  const create = target.querySelector<HTMLButtonElement>("button:not([type])")!;
  const type = (value: string) => {
    input.value = value;
    input.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
  };
  return { target, input, create, type, save, cancel };
}

describe("new topic form", () => {
  it("has a visible label and starts in the name field", () => {
    const { target, input } = show();
    expect(target.querySelector("label")!.textContent).toContain("New topic");
    expect(input.labels).toHaveLength(1);
    expect(document.activeElement).toBe(input);
  });

  it("creates on submit, and not with a blank name", async () => {
    const { create, input, type, save } = show();
    type("   ");
    expect(create.disabled).toBe(true);
    input.form!.requestSubmit();
    expect(save).not.toHaveBeenCalled();
    type(" Math ");
    input.form!.requestSubmit();
    await settle();
    expect(save).toHaveBeenCalledWith(" Math ");
  });

  it("cancels with Escape from the field or a button", () => {
    const { input, create, type, cancel } = show();
    type("Math");
    for (const node of [input, create])
      node.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    expect(cancel).toHaveBeenCalledTimes(2);
  });

  it("shows a refusal in place and lets the name be tried again", async () => {
    const save = vi
      .fn(async (_name: string) => {})
      .mockRejectedValueOnce({ message: "Name taken.", details: ["Math"] });
    const { target, input, create, type } = show(save);
    type("Math");
    create.focus();
    create.click();
    await settle();
    const alert = target.querySelector('[role="alert"]')!;
    expect(alert.textContent).toBe("Name taken. Math");
    expect(input.getAttribute("aria-describedby")).toBe(alert.id);
    expect(input.getAttribute("aria-invalid")).toBe("true");
    expect(document.activeElement).toBe(input);
    create.click();
    await settle();
    expect(target.querySelector('[role="alert"]')).toBeNull();
    expect(save).toHaveBeenCalledTimes(2);
  });
});
