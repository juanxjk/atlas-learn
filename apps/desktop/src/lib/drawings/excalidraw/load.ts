// The one way the app loads Excalidraw. It reads `EXCALIDRAW_ASSET_PATH` to find its fonts, so
// the path is set first: the fonts then come from the app itself, never from a remote server.

/** Where `vite.excalidraw.ts` serves and copies the fonts. */
export const ASSET_PATH = "/excalidraw/";

export function loadExcalidraw(): Promise<typeof import("@excalidraw/excalidraw")> {
  (window as unknown as { EXCALIDRAW_ASSET_PATH: string }).EXCALIDRAW_ASSET_PATH = ASSET_PATH;
  return import("@excalidraw/excalidraw");
}
