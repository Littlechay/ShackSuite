<!--
  Stop buttons for WSJT-X's transmitter, shown wherever its transmit state is: while it is
  transmitting or Enable Tx is on. Stop is its Halt Tx button; "After this one" only turns
  Enable Tx off, so the current transmission finishes.
-->
<script lang="ts">
  import { app } from "./state.svelte";

  let { compact = false }: { compact?: boolean } = $props();
</script>

{#if app.wsjtxTx}
  <span class="stop-tx">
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
