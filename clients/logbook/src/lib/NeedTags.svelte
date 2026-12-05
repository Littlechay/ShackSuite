<script lang="ts">
  import { TIER_LABEL, TIER_SHORT, needTag, needText, suspectText, tierClass, type Need, type Tier } from "@shacksuite/ui";

  interface Props {
    tier: Tier;
    needs: readonly Need[];
    /** Most need tags shown; the rest are summed up as "+n" with the full list as a tooltip. */
    max?: number;
    /** Leave out the tier tag (when the tier is shown some other way). */
    hideTier?: boolean;
    /** Short tier names ("ATNO" for "New country"), for cards and compact rows. */
    short?: boolean;
    /** The watch-list note or pattern, when the station is on the watch list. */
    watch?: string | null;
    /** Why the callsign may be a misreading (a spot's `suspect`), if it may. */
    suspect?: string | null;
  }
  let { tier, needs, max = 3, hideTier = false, short = false, watch = null, suspect = null }: Props = $props();

  // "New country" and "Unconfirmed country" already say what the ATNO and Unconfirmed tags
  // would, so with the tier shown those tags are left out.
  // A possibly misread callsign is lowered to "New call", so what it would be if real is
  // listed in full.
  const listed = $derived(
    hideTier || suspect
      ? needs
      : needs.filter((n) => !(n.award === "dxcc" && (n.kind === "new" || n.kind === "unconfirmed"))),
  );
  const shown = $derived(listed.slice(0, max));
  const rest = $derived(listed.slice(max));
  const quiet = $derived(tier === "worked" || tier === "confirmed" || tier === "new_call");
</script>

<span
  class="need-tags"
  title={[
    suspect ? `Possibly misread: ${suspectText(suspect)}. Check the callsign before chasing it.` : "",
    watch ? `On the watch list: ${watch}` : "",
    ...needs.map(needText),
  ]
    .filter(Boolean)
    .join("\n") || TIER_LABEL[tier]}
>
  {#if suspect}<span class="need suspect">{short ? "Busted?" : "Check call"}</span>{/if}
  {#if watch}<span class="need watch">★ {watch}</span>{/if}
  {#if !hideTier}
    <span class="tier-tag {tierClass(tier)}" class:quiet>{short ? TIER_SHORT[tier] : TIER_LABEL[tier]}</span>
  {/if}
  {#each shown as n, i (i)}
    <span class="need">{needTag(n)}</span>
  {/each}
  {#if rest.length}<span class="need more">+{rest.length}</span>{/if}
</span>
