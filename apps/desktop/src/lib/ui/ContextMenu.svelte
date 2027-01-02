<script lang="ts" module>
  import type { Component } from "svelte";

  export type MenuEntry = {
    label: string;
    icon: Component<{ size?: number; class?: string }>;
    run: () => void;
    disabled?: boolean;
    danger?: boolean;
    /** Draws a line above the entry. */
    divided?: boolean;
  };
</script>

<script lang="ts">
  import { menuPosition, type Anchor } from "./menuPosition";

  let {
    label,
    anchor,
    entries,
    close,
  }: {
    label: string;
    anchor: Anchor;
    entries: MenuEntry[];
    /** `back` asks for the focus to return to what the menu was opened from. */
    close: (back: boolean) => void;
  } = $props();

  let menu: HTMLDivElement;

  // Drawn in the body: no list that scrolls or clips, and no transformed box, can hold it.
  const float = (node: HTMLElement) => {
    document.body.appendChild(node);
    return () => node.remove();
  };
  const enabled = () => [...menu.querySelectorAll<HTMLButtonElement>("button:not(:disabled)")];
  const focus = (item: HTMLElement | undefined) => item?.focus({ preventScroll: true });

  // Placed again for each new anchor: the menu is measured first, so it never leaves the window.
  $effect(() => {
    const { left, top } = menuPosition(
      anchor,
      { width: menu.offsetWidth, height: menu.offsetHeight },
      { width: window.innerWidth, height: window.innerHeight },
    );
    menu.style.left = `${left}px`;
    menu.style.top = `${top}px`;
    menu.scrollTop = 0;
    focus(enabled()[0]);
  });

  /** Heard on the window: a click in a WebKit webview can leave the focus outside the menu. */
  function onkey(event: KeyboardEvent) {
    if (event.key === "Escape" || event.key === "Tab") {
      event.preventDefault();
      event.stopPropagation();
      close(true);
      return;
    }
    const items = enabled();
    const at = items.indexOf(document.activeElement as HTMLButtonElement);
    let next: number;
    if (event.key === "ArrowDown") next = (at + 1) % items.length;
    else if (event.key === "ArrowUp") next = at <= 0 ? items.length - 1 : at - 1;
    else if (event.key === "Home") next = 0;
    else if (event.key === "End") next = items.length - 1;
    else return;
    event.preventDefault();
    event.stopPropagation();
    focus(items[next]);
  }

  /** A press or a scroll anywhere else closes the menu; the focus goes where the user put it. */
  function outside(event: Event) {
    const target = event.target as Element;
    // The button that opened it closes it with its own click.
    const opener = event.type === "pointerdown" && target.closest?.('[aria-haspopup="menu"][aria-expanded="true"]');
    if (!menu.contains(target) && !opener) close(false);
  }
</script>

<svelte:window
  onkeydowncapture={onkey}
  onpointerdowncapture={outside}
  onscrollcapture={outside}
  onresize={() => close(false)}
  onblur={() => close(false)}
/>

<!-- The wrapper stays where Svelte put it; only the menu inside moves to the body. -->
<div class="contents">
  <div
    bind:this={menu}
    {@attach float}
    class="menu-box fixed z-40 max-h-[calc(100vh-1rem)] max-w-[calc(100vw-1rem)] min-w-48 overflow-y-auto text-[.9rem]"
    role="menu"
    aria-label={label}
    tabindex="-1"
    onmousedown={(e) => e.preventDefault()}
    oncontextmenu={(e) => e.preventDefault()}
  >
    {#each entries as entry (entry.label)}
      {#if entry.divided}<div class="mx-1 my-1 flex-none border-t border-line" role="separator"></div>{/if}
      <button
        class={["menu-item flex-none whitespace-nowrap focus:bg-accent/10", entry.danger && "text-bad!"]}
        role="menuitem"
        tabindex="-1"
        disabled={entry.disabled}
        onpointermove={(e) => focus(e.currentTarget)}
        onclick={entry.run}
      >
        <entry.icon size={15} class="flex-none" />
        {entry.label}
      </button>
    {/each}
  </div>
</div>
