import { t } from "../i18n.svelte";
import { formatTime, parseTime } from "./videoTime";

/**
 * Turns each time written in a note (`[1:30]`, marked by `render` as a `span.md-time`) into a button that seeks the
 * video above it. The buttons are made with the DOM, after the text was sanitized, and are never links. A time inside code, a
 * link or an escaped bracket was never marked, so it stays text.
 */
export function activateTimes(root: ParentNode, seek: (seconds: number, from: HTMLElement) => void) {
  for (const span of root.querySelectorAll<HTMLElement>("span.md-time")) {
    const text = span.textContent ?? "";
    const seconds = text.startsWith("[") && text.endsWith("]") ? parseTime(text.slice(1, -1)) : null;
    if (seconds === null) continue;
    const button = document.createElement("button");
    button.type = "button";
    button.className = "md-time-btn";
    button.textContent = text;
    button.setAttribute("aria-label", t("video.seekTo", { time: formatTime(seconds) }));
    button.addEventListener("click", () => seek(seconds, button));
    span.replaceWith(button);
  }
}
