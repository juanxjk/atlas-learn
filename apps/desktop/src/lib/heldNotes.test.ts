import { describe, expect, it, vi } from "vitest";
import type { HighlightChange } from "./api";
import { PER_CALL, storeHeld, without } from "./heldNotes";

const held = (changes: HighlightChange[]) => new Map(changes.map((c) => [c.id, c]));
const id = (i: number) => `id${String(i).padStart(4, "0")}`;
const bodyNaming = (n: number) => Array.from({ length: n }, (_, i) => `==w${i}=={id=${id(i)}}`).join(" ");

describe("storing the held highlight notes", () => {
  it("writes only the ids the saved text names, clearing ones included", async () => {
    let kept = held([
      { id: "aaaa", status: "study" },
      { id: "bbbb", note: "" },
      { id: "gone", note: "orphan" },
      { id: "lost", note: "", status: "" },
    ]);
    const write = vi.fn(async (_part: HighlightChange[]) => {});
    await storeHeld(kept, "A ==cup=={id=aaaa} and ==tea=={id=bbbb}.", write, (part) => (kept = without(kept, part)));
    expect(write).toHaveBeenCalledTimes(1);
    expect(write.mock.calls[0][0].map((c) => c.id)).toEqual(["aaaa", "bbbb"]);
    // A change for an id the text no longer names is never written: it stays held, in case the text names it again.
    expect([...kept.keys()]).toEqual(["gone", "lost"]);
  });

  it("writes a note and a clear for an id the text holds only inside code", async () => {
    const write = vi.fn(async (_part: HighlightChange[]) => {});
    const changes = held([{ id: "aaaa", note: "kept" }, { id: "bbbb", note: "" }, { id: "cccc", note: "orphan" }]);
    await storeHeld(changes, "~~~\n==a=={id=aaaa}\n~~~\n`id=bbbb` grid=cccc", write, () => {});
    expect(write.mock.calls[0][0].map((c) => c.id)).toEqual(["aaaa", "bbbb"]);
  });

  it("writes in parts and keeps what was not stored after a failure", async () => {
    const n = PER_CALL * 2 + 10;
    let kept = held(Array.from({ length: n }, (_, i) => ({ id: id(i), status: "study" as const })));
    const body = bodyNaming(n);
    const write = vi.fn(async (_part: HighlightChange[]) => {});
    write.mockImplementationOnce(async () => {}).mockImplementationOnce(async () => {
      throw new Error("disk full");
    });
    await expect(storeHeld(kept, body, write, (part) => (kept = without(kept, part)))).rejects.toThrow("disk full");
    expect(write.mock.calls.map((c) => c[0].length)).toEqual([PER_CALL, PER_CALL]);
    // The first part is stored and gone; the failed part and the last one are still held.
    expect(kept.size).toBe(PER_CALL + 10);
    expect(kept.has(id(0))).toBe(false);
    expect(kept.has(id(PER_CALL))).toBe(true);
    // Trying again writes just the rest.
    write.mockClear();
    await storeHeld(kept, body, write, (part) => (kept = without(kept, part)));
    expect(write.mock.calls.map((c) => c[0].length)).toEqual([PER_CALL, 10]);
    expect(kept.size).toBe(0);
  });

  it("keeps an entry changed again while its part was being stored", () => {
    const first = { id: "aaaa", note: "one" };
    const newer = { id: "aaaa", note: "two" };
    expect(without(held([newer]), [first]).get("aaaa")).toBe(newer);
    expect(without(held([first]), [first]).size).toBe(0);
  });

  it("writes nothing when nothing is held", async () => {
    const write = vi.fn(async () => {});
    await storeHeld(new Map(), "==a=={id=aaaa}", write, () => {});
    expect(write).not.toHaveBeenCalled();
  });
});
