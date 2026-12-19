<script lang="ts">
  // One group of the map's controls (Shade, Propagation, Layers, Labels) as a card whose
  // header is a single line: its title and what it is set to. Down the side the cards open in
  // place, like an accordion, and remember whether they are open. Along the top they open as
  // a panel over the map, so the map never moves, and close again on a click elsewhere or
  // Escape.
  import type { Snippet } from "svelte";
  import { mapPrefs, type MapCardId } from "./prefs.svelte";

  let {
    id,
    title,
    summary,
    active = false,
    stacked,
    align = "left",
    children,
  }: {
    id: MapCardId;
    title: string;
    /** What it is set to, in a few words, shown beside the title while folded. */
    summary: string;
    /** Something in it is switched on: the header is marked so. */
    active?: boolean;
    /** Down the side (or in the narrow-screen fold): opens in place. Otherwise over the map. */
    stacked: boolean;
    /** Which edge of the header the panel lines up with, along the top. */
    align?: "left" | "right";
    children: Snippet;
  } = $props();

  /** Along the top, open only while being used. */
  let popOpen = $state(false);
  const open = $derived(stacked ? mapPrefs.cards[id] : popOpen);
  let el: HTMLDivElement | undefined = $state();
  const bodyId = $derived(`map-card-${id}`);

  function toggle() {
    if (stacked) mapPrefs.setCard(id, !mapPrefs.cards[id]);
    else popOpen = !popOpen;
  }

  // Switching between top and side closes the floating panel.
  $effect(() => {
    if (stacked) popOpen = false;
  });

  $effect(() => {
    if (stacked || !popOpen) return;
    const close = (e: Event) => {
      if (e instanceof KeyboardEvent) {
        if (e.key === "Escape") {
          popOpen = false;
          el?.querySelector<HTMLButtonElement>(".map-card-head")?.focus();
        }
      } else if (el && !el.contains(e.target as Node)) {
        popOpen = false;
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

<div class="map-card" class:open class:stacked class:floating={!stacked} class:active bind:this={el}>
  <button
    type="button"
    class="map-card-head"
    aria-expanded={open}
    aria-controls={bodyId}
    title="{title}: {summary}"
    onclick={toggle}
  >
    <span class="chev" aria-hidden="true">▸</span>
    <span class="map-card-title">{title}</span>
    <span class="map-card-summary">{summary}</span>
  </button>
  {#if open}
    <div class="map-card-body" class:right={align === "right"} id={bodyId} role="group" aria-label={title}>
      {@render children()}
    </div>
  {/if}
</div>
