// Mounts the Excalidraw editor, written in React, into a plain element. Everything is loaded
// on demand so the rest of the app does not pay for it.
import { loadExcalidraw } from "./load";
import { blockDrops, pasteAllowed, withoutForeign } from "./scene";

export type SceneData = {
  elements: readonly unknown[];
  viewBackgroundColor: string;
  gridSize: number | null;
};

export type EditorOptions = {
  initial?: { elements?: readonly unknown[]; viewBackgroundColor?: string; gridSize?: number | null };
  theme: "light" | "dark";
  langCode?: string;
  onChange: () => void;
};

export type EditorHandle = {
  scene(): SceneData;
  unmount(): void;
};

type Api = {
  getAppState(): { viewBackgroundColor: string; gridSize: number | null };
  getSceneElements(): readonly unknown[];
  getSceneElementsIncludingDeleted(): readonly unknown[];
  updateScene(scene: { elements: readonly unknown[]; captureUpdate: unknown }): void;
};

export async function mountEditor(host: HTMLElement, options: EditorOptions): Promise<EditorHandle> {
  const [React, { createRoot }, ex] = await Promise.all([
    import("react"),
    import("react-dom/client"),
    loadExcalidraw(),
    import("@excalidraw/excalidraw/index.css"),
  ]);
  let api: Api | null = null;
  // Before the root is created, so these listeners run ahead of React's on the same element.
  const unblockDrops = blockDrops(host);
  const root = createRoot(host);
  const h = React.createElement;
  // A menu with only harmless items: no open, export, library or help links.
  const menu = h(ex.MainMenu, null, h(ex.MainMenu.DefaultItems.ClearCanvas), h(ex.MainMenu.DefaultItems.ToggleTheme));
  const props = {
    excalidrawAPI: (a: Api) => (api = a),
    initialData: {
      elements: options.initial?.elements ?? [],
      appState: {
        viewBackgroundColor: options.initial?.viewBackgroundColor ?? "#ffffff",
        gridSize: options.initial?.gridSize ?? null,
      },
    },
    theme: options.theme,
    langCode: options.langCode ?? "en",
    onChange: (elements: readonly unknown[]) => {
      // Drops are blocked above; this is the backstop for anything else that skips `onPaste`.
      // Foreign elements are taken out here. Removing them changes the scene again, but then
      // nothing is left.
      if (api && withoutForeign(elements)) {
        const current = api;
        queueMicrotask(() => {
          const kept = withoutForeign(current.getSceneElementsIncludingDeleted());
          // Not recorded in the history, so undo cannot bring them back.
          if (kept) current.updateScene({ elements: kept, captureUpdate: ex.CaptureUpdateAction.NEVER });
        });
      }
      options.onChange();
    },
    validateEmbeddable: false,
    // Pictures, embedded pages, custom data and links from the clipboard are not let in at all.
    onPaste: (data: { elements?: readonly unknown[]; files?: unknown }) => pasteAllowed(data),
    aiEnabled: false,
    onLinkOpen: (_el: unknown, ev: { preventDefault(): void }) => ev.preventDefault(),
    UIOptions: {
      canvasActions: { loadScene: false, export: false, saveAsImage: false, saveToActiveFile: false },
      tools: { image: false },
    },
  };
  root.render(h(ex.Excalidraw as never, props as never, menu));
  return {
    scene() {
      if (!api) throw new Error("editor not ready");
      const app = api.getAppState();
      return { elements: api.getSceneElements(), viewBackgroundColor: app.viewBackgroundColor, gridSize: app.gridSize };
    },
    unmount() {
      root.unmount();
      unblockDrops();
    },
  };
}
