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
    right?: string;
    /** Third line: what the station is doing, and when it was heard or spotted. */
    activity?: Snippet;
    busy?: boolean;
    old?: boolean;
    toMe?: boolean;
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
    right = "",
    activity,
    busy = false,
    old = false,
    toMe = false,
    action,
    onclick,
    ondblclick,
  }: Props = $props();

  const label = $derived(
    [call, TIER_LABEL[tier], ...needs.map(needText), left, right].filter(Boolean).join(", "),
  );
</script>

<button
  class="card {tierClass(tier)}"
  class:needed-tier={NEEDED_TIERS.includes(tier)}
  class:busy
  class:old
  class:to-me={toMe}
  title={`${action}\n${needs.map(needText).join("\n") || TIER_LABEL[tier]}`}
  aria-label="{label}. {action}"
  {onclick}
  {ondblclick}
>
  <span class="top">
    <span class="call">{call}</span>
    <span class="snr" title={figureTitle}>{figure}</span>
  </span>
  <span class="line"><span>{left}</span><span>{right}</span></span>
  {#if activity}<span class="line">{@render activity()}</span>{/if}
  <NeedTags {tier} {needs} max={3} short />
</button>
