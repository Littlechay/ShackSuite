<script lang="ts" generics="Id extends string">
  // The row of screen tabs. When they don't all fit, the ones at the end move into a More menu
  // and come back as the window widens ("priority plus"). The tab that is open always stays in
  // the row, in place of the last one that fits. Ctrl 1 to 9 reach any tab, shown or not.

  let {
    tabs,
    active,
    short = false,
    choose,
  }: {
    /** In order of importance: the last ones go into More first. */
    tabs: readonly { id: Id; label: string; short?: string; title?: string }[];
    active: Id;
    /** Shorter names, for narrower windows. */
    short?: boolean;
    choose: (id: Id) => void;
  } = $props();

  let row: HTMLDivElement | undefined = $state();
  let measure: HTMLDivElement | undefined = $state();
  let avail = $state(Infinity);
  let widths = $state<number[]>([]);
  let moreWidth = $state(70);

  const name = (t: (typeof tabs)[number]) => (short && t.short ? t.short : t.label);

  // The room for the row, and the width each tab needs, measured off screen.
  $effect(() => {
    if (!row) return;
    const ro = new ResizeObserver(() => (avail = row?.clientWidth ?? Infinity));
    ro.observe(row);
    return () => ro.disconnect();
  });
  $effect(() => {
    void [short, tabs];
    if (!measure) return;
    const kids = [...measure.children] as HTMLElement[];
    widths = kids.slice(0, -1).map((k) => k.offsetWidth);
    moreWidth = kids.at(-1)?.offsetWidth ?? 70;
  });

  /** How many tabs fit, from the first, leaving room for More when any are left over. */
  const fit = $derived.by(() => {
    if (widths.length !== tabs.length) return tabs.length;
    const total = widths.reduce((a, b) => a + b, 0);
    if (total <= avail) return tabs.length;
    let used = moreWidth;
    let n = 0;
    while (n < widths.length && used + widths[n] <= avail) used += widths[n++];
    return Math.max(1, n);
  });

  const shown = $derived.by(() => {
    const first = tabs.slice(0, fit);
    if (fit >= tabs.length || first.some((t) => t.id === active)) return first;
    const at = tabs.findIndex((t) => t.id === active);
    if (at < 0) return first;
    // The open tab takes the place of as many of the last ones as its width needs.
    let used = moreWidth + (widths[at] ?? 0);
    let n = 0;
    while (n < fit && used + (widths[n] ?? 0) <= avail) used += widths[n++];
    return [...tabs.slice(0, n), tabs[at]];
  });
  const hidden = $derived(tabs.filter((t) => !shown.includes(t)));

  let menu: HTMLDetailsElement | undefined = $state();
  let menuOpen = $state(false);
  $effect(() => {
    if (!menuOpen) return;
    const close = (e: Event) => {
      if (e instanceof KeyboardEvent) {
        if (e.key === "Escape") {
          menuOpen = false;
          menu?.querySelector("summary")?.focus();
        }
      } else if (menu && !menu.contains(e.target as Node)) menuOpen = false;
    };
    window.addEventListener("pointerdown", close);
    window.addEventListener("keydown", close);
    return () => {
      window.removeEventListener("pointerdown", close);
      window.removeEventListener("keydown", close);
    };
  });

  function pick(id: Id) {
    menuOpen = false;
    choose(id);
  }
  const keyFor = (id: Id) => {
    const i = tabs.findIndex((t) => t.id === id);
    return i >= 0 && i < 9 ? `Ctrl+${i + 1}` : "";
  };
</script>

<div class="tabs" role="tablist" aria-label="Views" bind:this={row}>
  {#each shown as t (t.id)}
    <button
      role="tab"
      aria-selected={active === t.id}
      class:active={active === t.id}
      title={[t.title, keyFor(t.id)].filter(Boolean).join(" · ") || undefined}
      onclick={() => choose(t.id)}>{name(t)}</button
    >
  {/each}
  {#if hidden.length > 0}
    <details class="tabs-more" bind:open={menuOpen} bind:this={menu}>
      <summary title="The other screens">More<span aria-hidden="true"> ▾</span></summary>
      <div class="tabs-more-menu" role="menu" aria-label="Other screens">
        {#each hidden as t (t.id)}
          <button role="menuitem" onclick={() => pick(t.id)}>
            <span>{t.label}</span><span class="muted mono">{keyFor(t.id)}</span>
          </button>
        {/each}
      </div>
    </details>
  {/if}
</div>

<!-- The same tabs, out of sight, to measure how wide each one is. -->
<div class="tabs tabs-measure" aria-hidden="true" bind:this={measure}>
  {#each tabs as t (t.id)}<button tabindex="-1">{name(t)}</button>{/each}
  <span class="tabs-more"><button tabindex="-1">More ▾</button></span>
</div>
