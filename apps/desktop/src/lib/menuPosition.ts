export type Anchor = {
  x: number;
  y: number;
  /** Where a menu that opens upwards ends; `y` when not given. */ above?: number;
};
type Size = { width: number; height: number };

/** Where a menu goes: at the anchor, flipped when it would leave the window, and always inside it. */
export function menuPosition(anchor: Anchor, menu: Size, page: Size, margin = 8): { left: number; top: number } {
  const place = (start: number, end: number, size: number, room: number) => {
    const at = start + size > room - margin ? end - size : start;
    return Math.max(margin, Math.min(at, room - size - margin));
  };
  return {
    left: place(anchor.x, anchor.x, menu.width, page.width),
    top: place(anchor.y, anchor.above ?? anchor.y, menu.height, page.height),
  };
}
