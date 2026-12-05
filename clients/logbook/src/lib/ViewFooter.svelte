<script lang="ts">
  // The key and notes below a list, folded away to a single line until opened, so the list
  // gets the height. Open or closed is remembered for each screen.
  import type { Snippet } from "svelte";
  import { layout } from "./layoutPrefs.svelte";

  let {
    id,
    label = "Key and notes",
    alert,
    children,
  }: {
    /** Which screen, for remembering open or closed. */
    id: string;
    label?: string;
    /** Something that must be seen even when folded (no country data loaded, say). */
    alert?: Snippet;
    children: Snippet;
  } = $props();

  const open = $derived(layout.footerOpen(id));
</script>

<div class="view-footer" class:open>
  <div class="footer-bar">
    <button
      type="button"
      class="footer-toggle"
      aria-expanded={open}
      onclick={() => layout.setFooterOpen(id, !open)}
      title={open ? "Fold the key and notes away" : "Show the colour key and notes"}
    >
      <span class="chev" aria-hidden="true">▸</span>{label}
    </button>
    {#if alert}<div class="footer-alert">{@render alert()}</div>{/if}
  </div>
  {#if open}
    <div class="footer-body">{@render children()}</div>
  {/if}
</div>
