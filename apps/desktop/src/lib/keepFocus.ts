import { tick } from "svelte";

/** Taken before an editor turns `inert` to save; a refused save gives the focus back to where it was. */
export function keepFocus(): () => Promise<void> {
  const was = document.activeElement;
  return async () => {
    await tick();
    if (was instanceof HTMLElement && (!document.activeElement || document.activeElement === document.body))
      was.focus();
  };
}
