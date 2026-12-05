<script lang="ts">
  // A small menu that drops down from a button: a <details> element, so it works with the
  // keyboard and screen readers, closed again by a click anywhere outside it or by Escape.
  import type { Snippet } from "svelte";

  let {
    label,
    children,
    title = "",
    align = "left",
    ariaLabel = "",
  }: {
    /** What the button shows. */
    label: Snippet;
    children: Snippet;
    title?: string;
    /** Which edge of the button the menu lines up with. */
    align?: "left" | "right";
    ariaLabel?: string;
  } = $props();

  let open = $state(false);
  let el: HTMLDetailsElement | undefined = $state();

  $effect(() => {
    if (!open) return;
    const close = (e: Event) => {
      if (e instanceof KeyboardEvent) {
        if (e.key === "Escape") {
          open = false;
          el?.querySelector("summary")?.focus();
        }
      } else if (el && !el.contains(e.target as Node)) {
        open = false;
      }
    };
    window.addEventListener("pointerdown", close);
    window.addEventListener("keydown", close);
    return () => {
      window.removeEventListener("pointerdown", close);
      window.removeEventListener("keydown", close);
    };
  });
</script>

<details class="menu" bind:open bind:this={el}>
  <summary {title} aria-label={ariaLabel || undefined}>{@render label()}</summary>
  <div class="menu-body" class:right={align === "right"} role="group" aria-label={ariaLabel || undefined}>
    {@render children()}
  </div>
</details>
