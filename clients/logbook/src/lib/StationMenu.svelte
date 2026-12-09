<script lang="ts">
  // The menu a right-click on a station opens: things to look at, never anything that calls
  // the station or changes the radio. Arrow keys move through it, Escape or a click outside
  // closes it.
  import { tick } from "svelte";
  import { latLonToLocator } from "@shacksuite/ui";
  import { propCard, placeName } from "./propCard.svelte";
  import { app } from "./state.svelte";

  let el: HTMLDivElement | undefined = $state();
  const menu = $derived(propCard.menu);
  /** A place on the map with no station: named by its locator and position. */
  const spot = $derived(menu?.target.spot ?? null);
  const title = $derived(menu ? (spot ? placeName(spot) : menu.target.call) : "");

  // Kept inside the window, and the first item focused, once the menu is drawn.
  let place = $state({ left: 0, top: 0 });
  $effect(() => {
    if (!menu) return;
    place = { left: menu.x, top: menu.y };
    void tick().then(() => {
      if (!el) return;
      const r = el.getBoundingClientRect();
      place = {
        left: Math.max(4, Math.min(menu.x, window.innerWidth - r.width - 4)),
        top: Math.max(4, Math.min(menu.y, window.innerHeight - r.height - 4)),
      };
      el.querySelector<HTMLButtonElement>("button")?.focus();
    });
  });

  $effect(() => {
    if (!menu) return;
    const outside = (e: Event) => {
      if (el && !el.contains(e.target as Node)) propCard.closeMenu(false);
    };
    const away = () => propCard.closeMenu(false);
    window.addEventListener("pointerdown", outside, true);
    window.addEventListener("blur", away);
    window.addEventListener("resize", away);
    return () => {
      window.removeEventListener("pointerdown", outside, true);
      window.removeEventListener("blur", away);
      window.removeEventListener("resize", away);
    };
  });

  function onkeydown(e: KeyboardEvent) {
    const items = el ? [...el.querySelectorAll<HTMLButtonElement>("button")] : [];
    const at = items.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === "Escape") {
      propCard.closeMenu();
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      const step = e.key === "ArrowDown" ? 1 : -1;
      items[(at + step + items.length) % items.length]?.focus();
    } else if (e.key === "Home") {
      items[0]?.focus();
    } else if (e.key === "End") {
      items[items.length - 1]?.focus();
    } else if (e.key === "Tab") {
      propCard.closeMenu();
    } else {
      return;
    }
    e.preventDefault();
  }

  function propagation() {
    if (!menu) return;
    propCard.show(menu.target);
    propCard.closeMenu(false);
  }

  async function copyLocator() {
    if (!spot) return;
    const loc = latLonToLocator(spot.lat, spot.lon, 6);
    propCard.closeMenu();
    try {
      await navigator.clipboard.writeText(loc);
      app.showNotice(`Copied ${loc}`, 3);
    } catch {
      app.showNotice(`Couldn't copy ${loc}`, 6, true);
    }
  }

  async function copyCall() {
    if (!menu) return;
    const call = menu.target.call;
    propCard.closeMenu();
    try {
      await navigator.clipboard.writeText(call);
      app.showNotice(`Copied ${call}`, 3);
    } catch {
      app.showNotice(`Couldn't copy ${call}`, 6, true);
    }
  }
</script>

{#if menu}
  <div
    class="station-menu"
    role="menu"
    tabindex="-1"
    aria-label={title}
    bind:this={el}
    style="left: {place.left}px; top: {place.top}px"
    {onkeydown}
    oncontextmenu={(e) => e.preventDefault()}
  >
    <div class="station-menu-head mono" aria-hidden="true">{title}</div>
    {#if spot}
      <button role="menuitem" onclick={propagation}>Propagation forecast to here…</button>
      <button role="menuitem" onclick={copyLocator}>Copy locator</button>
    {:else}
      <button role="menuitem" onclick={propagation}>Propagation and forecast…</button>
      <button role="menuitem" onclick={copyCall}>Copy callsign</button>
    {/if}
  </div>
{/if}
