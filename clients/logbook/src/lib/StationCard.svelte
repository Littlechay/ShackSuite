<script lang="ts">
  import { TIER_LABEL, NEEDED_TIERS, needText, tierClass, type Need, type Tier } from "@shacksuite/ui";
  import type { Snippet } from "svelte";
  import NeedTags from "./NeedTags.svelte";
  import { cardForecasts } from "./cardForecast.svelte";
  import { chanceWords, describeSnr, type SnrSample } from "@shacksuite/ui";
  import Sparkline from "./Sparkline.svelte";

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
    /** A right-click (or the menu key): the station menu. */
    oncontextmenu?: (e: MouseEvent) => void;
    /** For the forecast line: the band and mode it was spotted or heard on, and where it is. */
    path?: { band?: string | null; mode?: string | null; at?: { lat: number; lon: number } | null } | null;
    /** The station's signal reports while we have been hearing it, for a sparkline beside
     *  the figure; none drawn when not given. */
    trend?: readonly SnrSample[] | null;
    /** A silence longer than this breaks the sparkline (a few transmit periods). */
    trendBreakMs?: number;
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
    oncontextmenu,
    path = null,
    trend = null,
    trendBreakMs,
  }: Props = $props();

  const forecast = $derived(path ? cardForecasts.get(path.band, path.mode, path.at) : null);
  const forecastText = $derived(
    forecast
      ? `Forecast now: ${forecast.band} ${forecast.mode.toUpperCase()} ${Math.round(forecast.chance)}%, ${chanceWords(forecast.chance)}` +
          (forecast.heard ? `; ${forecast.band} heard on this path in the last 30 minutes` : "")
      : "",
  );

  const label = $derived(
    [call, suspect ? "possibly misread" : "", watch ? `watch list: ${watch}` : "", TIER_LABEL[tier], ...needs.map(needText), leftTitle || left, right, trend?.length ? describeSnr(trend) : "", forecastText].filter(Boolean).join(", "),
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
  {oncontextmenu}
>
  <span class="top">
    <span class="call">{call}</span>
    {#if trend}<Sparkline samples={trend} breakMs={trendBreakMs} />{/if}
    <span class="snr" title={figureTitle}>{figure}</span>
  </span>
  <span class="line"><span title={leftTitle || undefined}>{left}</span><span>{right}</span></span>
  {#if activity}<span class="line">{@render activity()}</span>{/if}
  {#if forecast}
    <span class="line card-forecast" title="{forecastText}. From the built-in model, for 100 W and simple antennas; right-click for the day chart.">
      <span class="cf-meter" aria-hidden="true"><span style="width: {Math.round(forecast.chance)}%"></span></span>
      <span>Forecast <span class="mono">{Math.round(forecast.chance)}%</span></span>
      {#if forecast.heard}<span class="cf-heard"><span class="pf-heard" aria-hidden="true"></span>heard</span>{/if}
    </span>
  {/if}
  <NeedTags {tier} {needs} max={3} short {watch} {suspect} />
</button>
