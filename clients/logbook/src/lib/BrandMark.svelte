<!--
  The Shack Suite mark: S in Morse, one dot per operator, turning into one signal.
  Drawn inline so it takes the theme's colours (--mark-*). The masters are in branding/.
-->
<script lang="ts">
  let { height = 20, label = "" }: { height?: number; label?: string } = $props();
</script>

<svg
  class="brand-mark"
  viewBox="4 30 92 40"
  height={height}
  width={(height * 92) / 40}
  role={label ? "img" : undefined}
  aria-label={label || undefined}
  aria-hidden={label ? undefined : "true"}
>
  <circle cx="16" cy="50" r="7" fill="var(--mark-1)" />
  <circle cx="32" cy="50" r="7" fill="var(--mark-2)" />
  <circle cx="48" cy="50" r="7" fill="var(--mark-3)" />
  <path
    d="M58 50 C61.5 28 66.5 28 70 50 S78.5 72 82 50 C83.2 43 84.8 43 86 50"
    fill="none"
    stroke="var(--mark-wave)"
    stroke-width="5"
    stroke-linecap="round"
    stroke-linejoin="round"
  />
</svg>
