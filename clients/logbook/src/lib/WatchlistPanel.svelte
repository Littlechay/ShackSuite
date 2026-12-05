<!--
  Settings: the watch list. Callsigns and patterns whose spots and decodes are marked with a
  Watch tag, and can sound an alert. Kept on the server, so every Logbook sees the same list.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import type { WatchEntry } from "@shacksuite/ui";
  import { app } from "./state.svelte";

  let entries = $state<WatchEntry[] | null>(null);
  let pattern = $state("");
  let note = $state("");
  let problem = $state<string | null>(null);
  let busy = $state(false);

  async function load() {
    const api = app.api;
    try {
      const list = await api.getWatchlist();
      if (api === app.api) entries = list;
      problem = null;
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    }
  }

  $effect(() => {
    void app.serverUrl;
    if (app.connected) untrack(() => void load());
  });

  async function save(next: WatchEntry[]) {
    busy = true;
    try {
      entries = await app.api.putWatchlist(next);
      problem = null;
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  const valid = (p: string) => /^[A-Za-z0-9/*?]{1,20}$/.test(p.trim());

  async function add(e: SubmitEvent) {
    e.preventDefault();
    const p = pattern.trim().toUpperCase();
    if (!entries) return;
    if (!valid(p)) {
      problem = "A pattern is letters, digits, / and the wildcards * and ?, up to 20 characters.";
      return;
    }
    if (entries.some((w) => w.pattern === p)) {
      problem = `${p} is already on the list.`;
      return;
    }
    await save([...entries, { pattern: p, note: note.trim() || null, enabled: true }]);
    if (!problem) pattern = note = "";
  }
</script>

<section class="panel">
  <div class="panel-head"><h2>Watch list</h2></div>
  <p class="muted note">
    Stations to look out for. Their spots and decodes get a <span class="need watch">★ Watch</span> tag with your note,
    and can sound an alert. A callsign or prefix matches every callsign that starts with it (<span class="mono"
      >VP8</span
    >); with <span class="mono">*</span> (any characters) or <span class="mono">?</span> (any one character) the whole
    callsign must match (<span class="mono">*/MM</span>, <span class="mono">3Y0?</span>). The list is kept on the server.
  </p>
  {#if problem}<p class="banner error" role="alert">{problem}</p>{/if}
  {#if entries}
    {#if entries.length}
      <table class="log compact watch-table">
        <thead><tr><th>Pattern</th><th>Note</th><th>On</th><th></th></tr></thead>
        <tbody>
          {#each entries as w, i (w.pattern)}
            <tr>
              <td class="call">{w.pattern}</td>
              <td>
                <input
                  value={w.note ?? ""}
                  aria-label="Note for {w.pattern}"
                  disabled={busy}
                  onchange={(e) =>
                    void save(entries!.map((x, j) => (j === i ? { ...x, note: e.currentTarget.value || null } : x)))}
                />
              </td>
              <td>
                <input
                  type="checkbox"
                  aria-label="Watch {w.pattern}"
                  checked={w.enabled}
                  disabled={busy}
                  onchange={(e) =>
                    void save(entries!.map((x, j) => (j === i ? { ...x, enabled: e.currentTarget.checked } : x)))}
                />
              </td>
              <td>
                <button disabled={busy} onclick={() => void save(entries!.filter((_, j) => j !== i))}>Remove</button>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else}
      <p class="muted">Nothing on the list yet.</p>
    {/if}
    <form class="row-actions watch-add" onsubmit={add}>
      <label class="inline">
        Callsign or pattern
        <input class="mono" bind:value={pattern} placeholder="3Y0J" autocomplete="off" spellcheck="false" />
      </label>
      <label class="inline">
        Note
        <input bind:value={note} placeholder="Bouvet DXpedition" autocomplete="off" />
      </label>
      <button type="submit" disabled={busy || !pattern.trim()}>Add</button>
    </form>
  {:else if !problem}
    <p class="muted">Loading…</p>
  {/if}
</section>
