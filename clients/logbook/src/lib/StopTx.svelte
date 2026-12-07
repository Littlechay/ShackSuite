<!--
  Stop buttons for WSJT-X's transmitter. Stop is its Halt Tx button; "After this one" only
  turns Enable Tx off, so the current transmission finishes.

  With `reserve`, the buttons keep their place while WSJT-X is connected but not transmitting
  (hidden, not removed), so nothing beside them moves when transmitting starts or stops.
-->
<script lang="ts">
  import { app } from "./state.svelte";

  let { compact = false, reserve = false }: { compact?: boolean; reserve?: boolean } = $props();

  const live = $derived(app.wsjtxTx);
</script>

{#if live || (reserve && app.wsjtx?.connected)}
  <span class="stop-tx" class:idle={!live} aria-hidden={!live} inert={!live}>
    <button
      class="danger stop-now"
      onclick={() => void app.stopWsjtx(false)}
      title="Stop transmitting now, as WSJT-X's Halt Tx button does"
    >
      ■ Stop TX
    </button>
    {#if !compact}
      <button
        onclick={() => void app.stopWsjtx(true)}
        title="Let this transmission finish, then send no more (turns Enable Tx off)"
      >
        After this one
      </button>
    {/if}
  </span>
{/if}
