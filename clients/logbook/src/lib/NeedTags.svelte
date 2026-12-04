<script lang="ts">
  import { TIER_LABEL, TIER_SHORT, needTag, needText, tierClass, type Need, type Tier } from "@shacksuite/ui";

  interface Props {
    tier: Tier;
    needs: readonly Need[];
    /** Most need tags shown; the rest are summed up as "+n" with the full list as a tooltip. */
    max?: number;
    /** Leave out the tier tag (when the tier is shown some other way). */
    hideTier?: boolean;
    /** Short tier names ("ATNO" for "New country"), for cards and compact rows. */
    short?: boolean;
  }
  let { tier, needs, max = 3, hideTier = false, short = false }: Props = $props();

  // "New country" and "Unconfirmed country" already say what the ATNO and Unconfirmed tags
  // would, so with the tier shown those tags are left out.
  const listed = $derived(
    hideTier ? needs : needs.filter((n) => !(n.award === "dxcc" && (n.kind === "new" || n.kind === "unconfirmed"))),
  );
  const shown = $derived(listed.slice(0, max));
  const rest = $derived(listed.slice(max));
  const quiet = $derived(tier === "worked" || tier === "confirmed" || tier === "new_call");
</script>

<span class="need-tags" title={needs.map(needText).join("\n") || TIER_LABEL[tier]}>
  {#if !hideTier}
    <span class="tier-tag {tierClass(tier)}" class:quiet>{short ? TIER_SHORT[tier] : TIER_LABEL[tier]}</span>
  {/if}
  {#each shown as n, i (i)}
    <span class="need">{needTag(n)}</span>
  {/each}
  {#if rest.length}<span class="need more">+{rest.length}</span>{/if}
</span>
