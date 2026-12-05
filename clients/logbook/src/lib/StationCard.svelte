<script lang="ts">
  import { TIER_LABEL, NEEDED_TIERS, needText, tierClass, type Need, type Tier } from "@shacksuite/ui";
  import type { Snippet } from "svelte";
  import NeedTags from "./NeedTags.svelte";

  interface Props {
    call: string;
    tier: Tier;
    needs: readonly Need[];
    /** Shown top right: a signal report or a frequency. */
    figure: string;
    figureTitle?: string;
    /** Second line, left and right: country, distance. */
    left?: string;
    /** Tooltip for the left text: the full country name when it is shortened. */
    leftTitle?: string;
    right?: string;
    /** Third line: what the station is doing, and when it was heard or spotted. */
    activity?: Snippet;
    busy?: boolean;
    old?: boolean;
    toMe?: boolean;
    /** The watch-list note or pattern, when the station is on the watch list. */
    watch?: string | null;
    /** Why the callsign may be a misreading, if it may. */
    suspect?: string | null;
    /** What a click does, as a tooltip ("Call K1ABC in WS"). */
    action: string;
    onclick: () => void;
    ondblclick?: () => void;
  }
  let {
    call,
    tier,
    needs,
    figure,
    figureTitle,
    left = "",
    leftTitle = "",
    right = "",
    activity,
    busy = false,
    old = false,
    toMe = false,
    watch = null,
    suspect = null,
    action,
    onclick,
    ondblclick,
  }: Props = $props();

  const label = $derived(
    [call, suspect ? "possibly misread" : "", watch ? `watch list: ${watch}` : "", TIER_LABEL[tier], ...needs.map(needText), leftTitle || left, right].filter(Boolean).join(", "),
  );
</script>

<button
  class="card {tierClass(tier)}"
  class:needed-tier={NEEDED_TIERS.includes(tier)}
  class:busy
  class:old
  class:to-me={toMe}
  class:watched={!!watch}
  class:suspect={!!suspect}
  title={`${action}\n${needs.map(needText).join("\n") || TIER_LABEL[tier]}`}
  aria-label="{label}. {action}"
  {onclick}
  {ondblclick}
>
  <span class="top">
    <span class="call">{call}</span>
    <span class="snr" title={figureTitle}>{figure}</span>
  </span>
  <span class="line"><span title={leftTitle || undefined}>{left}</span><span>{right}</span></span>
  {#if activity}<span class="line">{@render activity()}</span>{/if}
  <NeedTags {tier} {needs} max={3} short {watch} {suspect} />
</button>
