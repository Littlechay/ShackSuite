<script lang="ts">
  // The map's key: folds to its title bar, and can be dragged anywhere on the map by its
  // handle (or moved with the arrow keys). Where it is, and whether it is open, is remembered
  // on this computer. Home, or double-clicking the title, puts it back in its corner.
  import { onMount, type Snippet } from "svelte";
  import { layout } from "../layoutPrefs.svelte";

  let { children, onmoved }: { children: Snippet; onmoved?: () => void } = $props();

  let el: HTMLDivElement | undefined = $state();
  /** Where it is drawn: the saved place, kept inside the map as the window changes. */
  let shown = $state<{ x: number; y: number } | null>(null);
  let drag: { dx: number; dy: number; id: number } | null = null;

  function stageRect(): DOMRect | null {
    return el?.parentElement?.getBoundingClientRect() ?? null;
  }

  /** Keeps the key wholly on the map. */
  function clamp(x: number, y: number): { x: number; y: number } {
    const stage = stageRect();
    if (!stage || !el) return { x, y };
    const maxX = Math.max(0, stage.width - el.offsetWidth - 4);
    const maxY = Math.max(0, stage.height - el.offsetHeight - 4);
    return { x: Math.min(Math.max(4, x), maxX), y: Math.min(Math.max(4, y), maxY) };
  }

  function place() {
    const spot = layout.keySpot;
    shown = spot ? clamp(spot.x, spot.y) : null;
    onmoved?.();
  }

  onMount(() => {
    place();
    const stage = el?.parentElement;
    if (!stage || !el) return;
    const observer = new ResizeObserver(() => place());
    observer.observe(stage);
    observer.observe(el);
    return () => observer.disconnect();
  });

  function grab(event: PointerEvent) {
    if (!el || event.button !== 0) return;
    const r = el.getBoundingClientRect();
    drag = { dx: event.clientX - r.left, dy: event.clientY - r.top, id: event.pointerId };
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    event.preventDefault();
  }

  function move(event: PointerEvent) {
    const stage = stageRect();
    if (!drag || drag.id !== event.pointerId || !stage) return;
    shown = clamp(event.clientX - stage.left - drag.dx, event.clientY - stage.top - drag.dy);
    onmoved?.();
  }

  function drop(event: PointerEvent) {
    if (!drag || drag.id !== event.pointerId) return;
    drag = null;
    if (shown) layout.keySpot = { ...shown };
  }

  function reset() {
    layout.keySpot = null;
    place();
  }

  function nudge(event: KeyboardEvent) {
    const step = event.shiftKey ? 40 : 10;
    const moves: Record<string, [number, number]> = {
      ArrowLeft: [-step, 0],
      ArrowRight: [step, 0],
      ArrowUp: [0, -step],
      ArrowDown: [0, step],
    };
    if (event.key === "Home") {
      event.preventDefault();
      reset();
      return;
    }
    const d = moves[event.key];
    const stage = stageRect();
    if (!d || !el || !stage) return;
    event.preventDefault();
    const r = el.getBoundingClientRect();
    shown = clamp(r.left - stage.left + d[0], r.top - stage.top + d[1]);
    layout.keySpot = { ...shown };
    onmoved?.();
  }

  function fold() {
    layout.keyOpen = !layout.keyOpen;
    // Its size changes: let the map move labels out from under it.
    requestAnimationFrame(() => place());
  }
</script>

<div
  class="map-key"
  class:placed={shown !== null}
  class:folded={!layout.keyOpen}
  bind:this={el}
  data-map-overlay
  style={shown ? `left: ${shown.x}px; top: ${shown.y}px;` : undefined}
>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="map-key-head" ondblclick={reset}>
    <button
      type="button"
      class="map-key-grip"
      aria-label="Move the key: drag it, or use the arrow keys. Home puts it back in its corner."
      title="Drag to move the key (double-click the title, or press Home, to put it back)"
      onpointerdown={grab}
      onpointermove={move}
      onpointerup={drop}
      onpointercancel={drop}
      onkeydown={nudge}><span aria-hidden="true">⠿</span></button
    >
    <span class="map-key-title">Key</span>
    <button
      type="button"
      class="map-key-fold"
      aria-expanded={layout.keyOpen}
      title={layout.keyOpen ? "Fold the key away" : "Open the key"}
      onclick={fold}>{layout.keyOpen ? "Hide" : "Show"}</button
    >
  </div>
  {#if layout.keyOpen}
    <ul class="map-key-list" aria-label="Key">
      {@render children()}
    </ul>
  {/if}
</div>
