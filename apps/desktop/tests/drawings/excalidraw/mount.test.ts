// @vitest-environment jsdom
// The real Excalidraw, on a canvas that draws nothing: what `scene()` gives while the editor starts.
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import { type EditorHandle, type EditorOptions, mountEditor } from "$lib/drawings/excalidraw/mount";

const context = () =>
  new Proxy({}, { get: (_, key) => (key === "measureText" ? () => ({ width: 1 }) : () => {}), set: () => true });

beforeAll(() => {
  // What jsdom lacks and Excalidraw needs to start.
  Object.assign(window, {
    FontFace: class {
      load = async () => this;
    },
    Path2D: class {},
    matchMedia: () => ({ matches: false, addEventListener() {}, removeEventListener() {}, addListener() {} }),
  });
  HTMLCanvasElement.prototype.getContext = context as never;
  Object.defineProperty(document, "fonts", {
    value: { add() {}, has: () => false, load: async () => [], check: () => true, forEach() {}, addEventListener() {} },
  });
});

let handle: EditorHandle | null = null;
afterEach(() => {
  handle?.unmount();
  handle = null;
  document.body.replaceChildren();
});

const stored: EditorOptions["initial"] = {
  elements: [{ type: "rectangle", id: "a", x: 0, y: 0, width: 10, height: 10 }],
  viewBackgroundColor: "#ff0000",
  gridSize: 40,
};

const read = () => {
  try {
    const scene = handle!.scene();
    return `${scene.elements.length} ${scene.viewBackgroundColor} ${scene.gridSize}`;
  } catch {
    return "not ready";
  }
};

// Node's, which React schedules its work with here; the app's types have no Node.
const { setImmediate } = globalThis as unknown as { setImmediate: (run: () => void) => void };

/** Mounts, then reads the scene at every turn of the event loop, which is when a key press or a click runs. */
async function samples(initial: EditorOptions["initial"]) {
  let loaded = 0;
  handle = await mountEditor(document.body.appendChild(document.createElement("div")), {
    initial,
    theme: "light",
    onChange: () => loaded++,
    onFail: () => {},
  });
  const seen = [read()];
  // Bounded by time and not by a number of turns: how many turns a load takes depends on the machine.
  const until = Date.now() + 20_000;
  for (let turn = 0; Date.now() < until && !(loaded && turn > 100); turn++) {
    await new Promise<void>((done) => setImmediate(done));
    const now = read();
    if (seen.at(-1) !== now) seen.push(now);
  }
  return seen;
}

describe("mountEditor", () => {
  it("never hands out a scene before the stored one has loaded", async () => {
    expect(await samples(stored)).toEqual(["not ready", "1 #ff0000 40"]);
  }, 30_000);

  it("hands out an empty scene once it has loaded, so an emptied drawing can be saved", async () => {
    expect(await samples({ elements: [] })).toEqual(["not ready", "0 #ffffff 20"]);
    handle!.unmount();
    handle = null;
    await samples(stored);
    const editor = document.querySelector<HTMLElement>(".excalidraw")!;
    const press = (key: string, ctrlKey = false) =>
      editor.dispatchEvent(
        new KeyboardEvent("keydown", { key, code: `Key${key.toUpperCase()}`, ctrlKey, bubbles: true }),
      );
    press("a", true);
    await new Promise((done) => setTimeout(done, 50));
    press("Delete");
    await new Promise((done) => setTimeout(done, 50));
    expect(read()).toBe("0 #ff0000 40");
  }, 30_000);
});

describe("mountEditor, when the editor stops", () => {
  it("hands out no scene and says so, so an emptied canvas is not saved", async () => {
    // A scene the core accepts and Excalidraw cannot draw: the frame's name is not text. It is far below the
    // view, so the drawing loads and the editor stops only when the reader gets there.
    const frame = { type: "frame", id: "f", x: 0, y: 100_000, width: 100, height: 100, name: {} };
    let failed = 0;
    let loaded = false;
    handle = await mountEditor(document.body.appendChild(document.createElement("div")), {
      initial: { elements: [...stored!.elements!, frame] },
      theme: "light",
      onChange: () => (loaded = true),
      onFail: () => failed++,
    });
    const until = Date.now() + 20_000;
    while (Date.now() < until && !loaded) await new Promise<void>((done) => setImmediate(done));
    expect(handle.scene().elements).toHaveLength(2);
    // Scrolls down to the frame.
    document
      .querySelector("canvas.interactive")!
      .dispatchEvent(new WheelEvent("wheel", { deltaY: 100_000, bubbles: true, cancelable: true }));
    await vi.waitFor(() => expect(failed).toBe(1), { timeout: 20_000 });
    expect(read()).toBe("not ready");
  }, 30_000);
});
