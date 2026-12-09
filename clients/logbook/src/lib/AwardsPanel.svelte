<!--
  Settings: awards. Which awards spots and decodes are checked against, and which
  confirmations count. Saved as soon as a box is changed.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import { AWARD_LABEL, type Award, type AwardSettings } from "@shacksuite/ui";
  import { app } from "./state.svelte";
  import { confirmSources } from "./confirmSources.svelte";

  const AWARDS: Award[] = ["dxcc", "waz", "itu", "was", "grid", "wpx", "iota", "sota", "pota"];
  const SOURCES: { key: keyof AwardSettings["confirm"]; label: string }[] = [
    { key: "lotw", label: "LoTW" },
    { key: "card", label: "QSL cards" },
    { key: "eqsl", label: "eQSL" },
    { key: "qrz", label: "QRZ Logbook" },
    { key: "clublog", label: "Club Log matches" },
  ];

  let settings = $state<AwardSettings | null>(null);
  let busy = $state(false);
  let problem = $state<string | null>(null);

  async function load() {
    const api = app.api;
    try {
      const s = await api.getAwardSettings();
      if (api === app.api) settings = s;
      problem = null;
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    }
  }

  $effect(() => {
    void app.serverUrl;
    if (app.connected) untrack(() => void load());
  });

  async function save(next: AwardSettings) {
    const before = settings;
    settings = next;
    busy = true;
    problem = null;
    try {
      settings = await app.api.putAwardSettings(next);
      void confirmSources.load();
    } catch (e) {
      settings = before;
      problem = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  function toggleAward(award: Award, on: boolean) {
    if (!settings) return;
    const awards = on ? [...settings.awards, award] : settings.awards.filter((a) => a !== award);
    void save({ ...settings, awards });
  }

  function toggleSource(key: keyof AwardSettings["confirm"], on: boolean) {
    if (!settings) return;
    void save({ ...settings, confirm: { ...settings.confirm, [key]: on } });
  }
</script>

<section class="panel">
  <div class="panel-head"><h2>Awards</h2></div>
  <p class="muted note">
    Spots and decodes are checked against your log for these awards, and coloured and tagged by what they would add.
    Untick the ones you don't want to hear about.
    <button class="link help-link" onclick={() => app.openHelp("12-statuses-and-colours", "station-tiers")}>More on this</button>
  </p>
  {#if problem}<p class="banner error" role="alert">{problem}</p>{/if}
  {#if settings}
    {@const s = settings}
    <fieldset class="settings-map">
      <legend>Look for</legend>
      <div class="check-grid">
        {#each AWARDS as a (a)}
          <label class="check">
            <input
              type="checkbox"
              checked={s.awards.includes(a)}
              disabled={busy || !app.connected}
              onchange={(e) => toggleAward(a, e.currentTarget.checked)}
            />
            {AWARD_LABEL[a]}
          </label>
        {/each}
      </div>
    </fieldset>
    <fieldset class="settings-map">
      <legend>A QSO counts as confirmed by</legend>
      <div class="check-grid">
        {#each SOURCES as src (src.key)}
          <label class="check">
            <input
              type="checkbox"
              checked={s.confirm[src.key]}
              disabled={busy || !app.connected}
              onchange={(e) => toggleSource(src.key, e.currentTarget.checked)}
            />
            {src.label}
          </label>
        {/each}
      </div>
      <p class="muted note">
        DXCC accepts LoTW and QSL cards only. A country with no QSO confirmed this way shows as
        <em>Unconfirmed country</em>, the most wanted after a new one. QRZ confirmations come from the download under QRZ.com:
        background work, or from importing a QRZ Logbook ADIF file.
      </p>
    </fieldset>
  {:else if !problem}
    <p class="muted">Loading…</p>
  {/if}
</section>
