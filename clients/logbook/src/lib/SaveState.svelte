<!-- What happened to the last change on a settings panel: "Saving…", then "Saved". A failure is
     shown by the panel itself, with the server's reasons. -->
<script lang="ts">
  import type { AutoSave } from "./autosave.svelte";

  let { auto }: { auto: AutoSave } = $props();
</script>

<span class="save-state" aria-live="polite">
  {#if auto.state === "saving"}<span class="muted">Saving…</span>
  {:else if auto.state === "saved"}<span class="ok-text">Saved</span>{/if}
</span>
