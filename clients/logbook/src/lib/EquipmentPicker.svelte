<!--
  The equipment in use: radio, antenna (remembered for each band) and power. Shared by every
  Logbook through the server, and used by forecasts and for the QSOs logged. Shown in the
  operating panel and on the New QSO screen; set up under Settings, Equipment.
-->
<script lang="ts">
  import { antennaFor, antennasFor, describeAntenna, powerInUse, radioInUse } from "@shacksuite/ui";
  import { tick } from "svelte";
  import { app } from "./state.svelte";

  let { band, compact = false, disabled = false }: { band: string; compact?: boolean; disabled?: boolean } = $props();

  const eq = $derived(app.equipment);
  const radios = $derived(eq?.radios ?? []);
  const radio = $derived(radioInUse(eq));
  const choices = $derived(antennasFor(eq, band));
  const antenna = $derived(antennaFor(eq, band));
  const power = $derived(powerInUse(eq));

  /** Opens Settings at Equipment. */
  async function setUp() {
    app.tab = "settings";
    await tick();
    requestAnimationFrame(() => document.getElementById("settings-equipment")?.scrollIntoView({ block: "start" }));
  }

  function setPower(text: string) {
    const w = Number(text);
    if (text.trim() === "") void app.useEquipment({ power_w: null });
    else if (Number.isFinite(w) && w > 0) void app.useEquipment({ power_w: w });
  }
</script>

{#if eq && radios.length === 0 && (eq.antennas ?? []).length === 0}
  <div class="equipment-picker" class:compact>
    <button type="button" class="link" onclick={() => void setUp()} title="Settings, Equipment: then each QSO records them, and forecasts use them"
      >Set up radios and antennas</button
    >
  </div>
{:else if eq}
  <div class="equipment-picker" class:compact role="group" aria-label="Equipment in use">
    {#if radios.length > 1}
      <label>
        {#if !compact}<span>Radio</span>{/if}
        <select
          value={radio?.id ?? ""}
          {disabled}
          aria-label="Radio"
          onchange={(e) => void app.useEquipment({ radio: e.currentTarget.value, power_w: null })}
        >
          {#each radios as r (r.id)}<option value={r.id}>{r.name}</option>{/each}
        </select>
      </label>
    {:else if radio}
      <span class="radio-name" title="The radio in use (Settings, Equipment)">{radio.name}</span>
    {/if}
    {#if choices.length > 0}
      <label>
        {#if !compact}<span>Antenna{band ? ` on ${band}` : ""}</span>{/if}
        <select
          value={antenna?.id ?? ""}
          disabled={disabled || !band}
          aria-label="Antenna{band ? ` on ${band}` : ''}"
          title={antenna ? `${describeAntenna(antenna.antenna)}. Remembered for ${band || "this band"}.` : ""}
          onchange={(e) => void app.useEquipment({ antennas: { [band]: e.currentTarget.value } })}
        >
          {#each choices as a (a.id)}<option value={a.id}>{a.name}</option>{/each}
        </select>
      </label>
    {:else if band}
      <span class="muted small" title="Settings → Equipment">No antenna for {band}</span>
    {/if}
    <label class="power">
      {#if !compact}<span>Power in use (W)</span>{/if}
      <input
        class="mono"
        inputmode="decimal"
        autocomplete="off"
        value={power ?? ""}
        placeholder="W"
        {disabled}
        aria-label="Power in use, watts"
        title="The power usually run: QSOs record it unless the QSO's own power is given"
        onchange={(e) => setPower(e.currentTarget.value)}
      />{#if compact}<span class="muted small">W</span>{/if}
    </label>
  </div>
{/if}

<style>
  .equipment-picker {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 0.75rem;
    align-items: end;
  }
  .equipment-picker label {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
  }
  .equipment-picker.compact {
    gap: 0.35rem;
    align-items: center;
  }
  .equipment-picker.compact label {
    flex-direction: row;
    align-items: center;
    gap: 0.2rem;
  }
  .radio-name {
    white-space: nowrap;
  }
  .power input {
    width: 5.5em;
  }
  .compact .power input {
    width: 4em;
  }
</style>
