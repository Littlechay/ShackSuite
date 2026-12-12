<script lang="ts">
  import { describeSnr, sparkline, type SnrSample } from "@shacksuite/ui";

  interface Props {
    /** The station's signal reports, oldest first. */
    samples: readonly SnrSample[];
    /** A silence longer than this breaks the line. */
    breakMs?: number;
  }
  let { samples, breakMs = 90_000 }: Props = $props();

  // Drawn in a fixed box stretched to the space the card gives it; strokes and the end dot
  // keep their size whatever the stretch (non-scaling stroke).
  const W = 60;
  const H = 16;
  const line = $derived(sparkline(samples, { width: W, height: H, pad: 2, minSpanDb: 10, breakMs }));
  const text = $derived(describeSnr(samples));
</script>

<!-- The space is always kept, heard once or not yet, so cards don't shift as lines appear. -->
<span class="spark" title={text || undefined}>
  {#if line}
    <svg viewBox="0 0 {W} {H}" preserveAspectRatio="none" aria-hidden="true" focusable="false">
      {#if samples.length > 1}<path class="spark-line" d={line.path} />{/if}
      <path class="spark-end" d="M{line.last.x} {line.last.y} h0" />
    </svg>
  {/if}
</span>
