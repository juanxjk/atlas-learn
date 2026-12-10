// Mounts the Excalidraw editor, written in React, into a plain element. Everything is loaded
// on demand so the rest of the app does not pay for it.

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
};

export async function mountEditor(host: HTMLElement, options: EditorOptions): Promise<EditorHandle> {
  (window as unknown as { EXCALIDRAW_ASSET_PATH: string }).EXCALIDRAW_ASSET_PATH = "/excalidraw/";
  const [React, { createRoot }, ex] = await Promise.all([
    import("react"),
    import("react-dom/client"),
    import("@excalidraw/excalidraw"),
    import("@excalidraw/excalidraw/index.css"),
  ]);
  let api: Api | null = null;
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
    onChange: () => options.onChange(),
    validateEmbeddable: false,
    // Pasted pictures would become image elements, which cannot be saved.
    onPaste: (data: { files?: unknown }) => !data.files || Object.keys(data.files as object).length === 0,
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
    },
  };
}
