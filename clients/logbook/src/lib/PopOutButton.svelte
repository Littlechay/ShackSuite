<script lang="ts">
  // Opens this screen in a window of its own (popout.ts). Not shown in a pop-out itself.
  import { app } from "./state.svelte";
  import { popoutView, POPOUT_TITLES, type PopoutView } from "./popout";
  import { openPopout } from "./windowCtl";

  let { view }: { view: PopoutView } = $props();

  function open() {
    openPopout(view, POPOUT_TITLES[view]).catch((e) =>
      app.showNotice(`Couldn't open a window for ${POPOUT_TITLES[view]}: ${e instanceof Error ? e.message : e}`, 6, true),
    );
  }
</script>

{#if !popoutView}
  <button class="icon popout-button" onclick={open} title="Open {POPOUT_TITLES[view]} in a window of its own, to put on another screen" aria-label="Open {POPOUT_TITLES[view]} in its own window">
    <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M9 2.5h4.5V7M13.5 2.5 7.5 8.5M11.5 9.5v4h-9v-9h4" /></svg>
  </button>
{/if}
