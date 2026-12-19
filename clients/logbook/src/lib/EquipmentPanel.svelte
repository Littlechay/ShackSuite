<!--
  Settings: the station's equipment. Radios (with the power usually run) and antennas (with
  what the propagation model needs: type, height, ground, which way it points, the bands it
  is used on), and what forecasts assume of the station at the other end. Kept on the
  server; which radio and antenna are in use is chosen in the operating panel.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import {
    ALL_BANDS,
    ANTENNA_KINDS,
    ApiError,
    GROUNDS,
    HF_BANDS,
    RADIALS,
    antennaKind,
    defaultAntenna,
    defaultModel,
    describeAntenna,
    newId,
    stationBands,
    type Antenna,
    type AntennaType,
    type Equipment,
  } from "@shacksuite/ui";
  import { app } from "./state.svelte";
  import { AutoSave } from "./autosave.svelte";
  import SaveState from "./SaveState.svelte";

  let draft = $state<Equipment | null>(null);
  let problems = $state<string[]>([]);
  let busy = $state(false);
  let saved = $state(false);
  let dirty = $state(false);

  // Start from the server's copy, and follow it while nothing is being changed here.
  $effect(() => {
    const e = app.equipment;
    untrack(() => {
      if (e && !dirty) draft = structuredClone($state.snapshot(e)) as Equipment;
    });
  });

  function edited() {
    dirty = true;
    saved = false;
    equipSave.edited();
  }

  /** A change made by a button (add, remove, a band) is saved at once; text and number boxes
   *  are saved when you leave them, lists and ticks when changed (the form's change event). */
  function changed() {
    edited();
    void equipSave.request();
  }

  /** The bands offered for an antenna: the station's bands, and any it already lists. */
  const bandList = (chosen: readonly string[]) => {
    const base = stationBands(app.bands, [...HF_BANDS, "6m", "2m", "70cm"]);
    return ALL_BANDS.filter((b) => base.includes(b) || chosen.includes(b));
  };

  function addRadio() {
    if (!draft) return;
    const list = draft.radios ?? [];
    // A name to start with, as the server keeps only named equipment: change it to suit.
    draft.radios = [...list, { id: newId("r", list), name: `Radio ${list.length + 1}`, power_w: 100 }];
    changed();
  }

  function addAntenna() {
    if (!draft) return;
    const list = draft.antennas ?? [];
    draft.antennas = [
      ...list,
      { id: newId("a", list), name: `Antenna ${list.length + 1}`, bands: [], antenna: defaultAntenna("dipole") },
    ];
    changed();
  }

  function setType(antenna: Antenna, type: AntennaType) {
    antenna.model = defaultModel(type);
    if (antennaKind(type).aim !== "beam") antenna.rotatable = false;
    edited();
  }

  function setParam(antenna: Antenna, key: string, text: string) {
    const n = Number(text);
    if (Number.isFinite(n)) (antenna.model as Record<string, unknown>)[key] = n;
    edited();
  }

  function setField(antenna: Antenna, key: string, value: string) {
    (antenna.model as Record<string, unknown>)[key] = value;
    edited();
  }

  function toggleBand(list: string[], band: string): string[] {
    edited();
    return list.includes(band) ? list.filter((b) => b !== band) : [...list, band];
  }

  async function save(): Promise<boolean> {
    if (!draft) return false;
    // Edits made while this save runs are saved by the next one; the form keeps them.
    const at = equipSave.edits;
    busy = true;
    saved = false;
    try {
      const out = await app.api.putEquipment($state.snapshot(draft) as Equipment);
      if (equipSave.edits === at) {
        dirty = false;
        draft = structuredClone(out);
      }
      app.equipment = out;
      problems = [];
      saved = true;
      return true;
    } catch (err) {
      problems = err instanceof ApiError ? err.message.split("; ") : [String(err)];
      return false;
    } finally {
      busy = false;
    }
  }
  const equipSave = new AutoSave(save);

  const param = (antenna: Antenna, key: string) => (antenna.model as Record<string, unknown>)[key];
</script>

{#snippet antennaFields(antenna: Antenna, label: string)}
  {@const kind = antennaKind(antenna.model.type)}
  <label>
    Type
    <select value={antenna.model.type} onchange={(e) => setType(antenna, e.currentTarget.value as AntennaType)} aria-label="{label}: type">
      {#each ANTENNA_KINDS as k (k.type)}<option value={k.type} title={k.hint}>{k.label}</option>{/each}
    </select>
  </label>
  {#each kind.params as p (p.key)}
    <label title={p.help ?? ""}>
      {p.label}{p.unit ? ` (${p.unit})` : ""}
      <input
        class="mono"
        type="number"
        min={p.min}
        max={p.max}
        step={p.step}
        value={param(antenna, p.key) as number}
        oninput={(e) => setParam(antenna, p.key, e.currentTarget.value)}
        aria-label="{label}: {p.label}"
      />
    </label>
  {/each}
  {#if antenna.model.type === "vertical"}
    <label>
      Radials
      <select value={param(antenna, "radials") as string} onchange={(e) => setField(antenna, "radials", e.currentTarget.value)}>
        {#each RADIALS as r (r.value)}<option value={r.value}>{r.label}</option>{/each}
      </select>
    </label>
  {/if}
  {#if antenna.model.type === "custom"}
    <label>
      Polarisation
      <select value={param(antenna, "polarisation") as string} onchange={(e) => setField(antenna, "polarisation", e.currentTarget.value)}>
        <option value="horizontal">Horizontal</option>
        <option value="vertical">Vertical</option>
      </select>
    </label>
  {/if}
  {#if antenna.model.type !== "reference"}
    <label>
      Ground
      <select bind:value={antenna.ground} onchange={edited} aria-label="{label}: ground">
        {#each GROUNDS as g (g.value)}<option value={g.value}>{g.label}</option>{/each}
      </select>
    </label>
  {/if}
  <p class="muted small hint">{kind.hint}.</p>
{/snippet}

<section class="panel" id="settings-equipment">
  <div class="panel-head"><h2>Equipment</h2></div>
  <p class="muted note">
    Your radios and antennas. Forecasts use the power in use and, on each band, the antenna in use there: its gain at
    the angle and heading each path needs, so a beam's direction, a dipole's height and a vertical's ground all count.
    QSOs you log record the radio, antenna and power (ADIF <span class="mono">MY_RIG</span>,
    <span class="mono">MY_ANTENNA</span>, <span class="mono">TX_PWR</span>), WSJT-X's included. Choose which are in use in
    the operating panel; it remembers the antenna for each band. Changes are saved as you make them.
    <button type="button" class="link help-link" onclick={() => app.openHelp("09-settings", "equipment")}>More</button>
  </p>

  {#if !draft}
    <p class="muted">{app.connected ? "Loading…" : "The server isn't reachable."}</p>
  {:else}
    <form class="entry equipment" onsubmit={equipSave.onsubmit} onchange={equipSave.onchange}>
      <fieldset>
        <legend>Radios</legend>
        {#each draft.radios ?? [] as radio, i (radio.id)}
          <div class="wide equipment-row">
            <label>
              Name
              <input bind:value={radio.name} oninput={edited} placeholder="IC-7300" aria-label="Radio {i + 1}: name" />
            </label>
            <label>
              Usual power (W)
              <input class="mono" type="number" min="0.01" step="any" bind:value={radio.power_w} oninput={edited} aria-label="Radio {i + 1}: power" />
            </label>
            <button type="button" onclick={() => { draft!.radios = draft!.radios!.filter((_, j) => j !== i); changed(); }}>Remove</button>
          </div>
        {:else}
          <p class="muted small wide">No radios yet: forecasts assume 100 W.</p>
        {/each}
        <div class="wide"><button type="button" onclick={addRadio}>Add a radio</button></div>
      </fieldset>

      <fieldset>
        <legend>Antennas</legend>
        {#each draft.antennas ?? [] as a, i (a.id)}
          {@const kind = antennaKind(a.antenna.model.type)}
          <div class="wide equipment-antenna">
            <div class="equipment-row">
              <label>
                Name
                <input bind:value={a.name} oninput={edited} placeholder="3-el SteppIR" aria-label="Antenna {i + 1}: name" />
              </label>
              {@render antennaFields(a.antenna, `Antenna ${i + 1}`)}
              {#if kind.aim !== "none"}
                <label title={kind.aim === "beam" ? "Where it points, when it is fixed" : "The direction it radiates best, at right angles to the wire"}>
                  {kind.aim === "beam" ? "Points to (°)" : "Broadside (°)"}
                  <input class="mono" type="number" min="0" max="359" step="1" bind:value={a.antenna.azimuth_deg} oninput={edited} disabled={a.antenna.rotatable} />
                </label>
              {/if}
              {#if kind.aim === "beam"}
                <label class="check">
                  <input type="checkbox" bind:checked={a.antenna.rotatable} onchange={edited} />
                  On a rotator
                </label>
              {/if}
            </div>
            <div class="band-group" role="group" aria-label="Antenna {i + 1}: bands">
              <span class="muted small">Bands{(a.bands ?? []).length === 0 ? " (none chosen: any band)" : ""}</span>
              {#each bandList(a.bands ?? []) as b (b)}
                <button
                  type="button"
                  class="chip"
                  class:on={(a.bands ?? []).includes(b)}
                  aria-pressed={(a.bands ?? []).includes(b)}
                  onclick={() => {
                    a.bands = toggleBand(a.bands ?? [], b);
                    void equipSave.request();
                  }}>{b}</button
                >
              {/each}
            </div>
            <div class="row-actions">
              <span class="muted small">{describeAntenna(a.antenna)}</span>
              <button type="button" onclick={() => { draft!.antennas = draft!.antennas!.filter((_, j) => j !== i); changed(); }}>Remove</button>
            </div>
          </div>
        {:else}
          <p class="muted small wide">No antennas yet: forecasts assume 2 dBi in every direction.</p>
        {/each}
        <div class="wide"><button type="button" onclick={addAntenna}>Add an antenna</button></div>
      </fieldset>

      {#if draft.far_end}
        <fieldset>
          <legend>The station at the other end</legend>
          <p class="muted small wide">
            What forecasts assume of the station you are working. Which way its antenna points isn't known, so its gain is
            averaged all round. The reference (100 W into 2 dBi) is what the model was tuned with; a dipole at 10 m is closer to
            a typical station on the low bands.
          </p>
          <div class="equipment-row">
            <label>
              Power (W)
              <input class="mono" type="number" min="0.01" step="any" bind:value={draft.far_end.power_w} oninput={edited} />
            </label>
            {@render antennaFields(draft.far_end.antenna, "The other station's antenna")}
          </div>
          <label class="check wide">
            <input type="checkbox" bind:checked={draft.two_way} onchange={edited} />
            Both ways must work: count the weaker of your signal there and theirs here
          </label>
        </fieldset>
      {/if}

      <div class="actions">
        <SaveState auto={equipSave} />
      </div>
      {#if problems.length > 0}
        <div class="banner error" role="alert">
          <ul>
            {#each problems as problem (problem)}<li>{problem}</li>{/each}
          </ul>
        </div>
      {/if}
    </form>
  {/if}
</section>

<style>
  /* One radio or antenna to a row, across the form's grid. */
  .equipment fieldset > .equipment-row,
  .equipment-antenna,
  .equipment .wide {
    grid-column: 1 / -1;
  }
  .equipment-row .hint {
    flex-basis: 100%;
    margin: 0;
  }
  .equipment-row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 0.75rem;
    align-items: end;
  }
  .equipment-row label {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
  }
  .equipment-row input[type="number"] {
    width: 6.5em;
  }
  .equipment-antenna {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    padding: 0.5rem 0;
    border-bottom: 1px solid var(--border, rgba(127, 127, 127, 0.25));
  }
  .equipment-antenna .row-actions {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
</style>
