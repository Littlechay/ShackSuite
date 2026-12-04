<script lang="ts">
  import { TIERS, TIER_LABEL, tierClass } from "@shacksuite/ui";
  import { app } from "./state.svelte";
</script>

<div class="tier-key muted" aria-label="Colour key">
  {#each TIERS.filter((t) => t !== "confirmed") as t (t)}
    <span class="tier-tag {tierClass(t)}">{t === "worked" ? "Worked or confirmed" : TIER_LABEL[t]}</span>
  {/each}
  <button class="link help-link" onclick={() => app.openHelp("12-statuses-and-colours", "station-tiers")}>What the colours mean</button>
</div>
