<!--
  The IOTA finder, under the IOTA award: QSOs with no IOTA reference that may count for a
  group, with the evidence, to tick and apply. Nothing changes until "Apply" is chosen.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import type { IotaStatus, IotaStrength, IotaSuggestion } from "@shacksuite/ui";
  import { app } from "./state.svelte";

  let status = $state<IotaStatus | null>(null);
  let list = $state<IotaSuggestion[] | null>(null);
  let problem = $state<string | null>(null);
  let message = $state<string | null>(null);
  let busy = $state<"update" | "load" | "find" | "apply" | null>(null);
  /** QSO id → the reference ticked for it. */
  let ticked = $state<Record<number, string>>({});
  /** QSO id → the reference chosen in its list (the best one unless changed). */
  let chosen = $state<Record<number, string>>({});
  let least = $state<IotaStrength>("likely");
  let find = $state("");
  let shown = $state(200);

  const RANK: Record<IotaStrength, number> = { possible: 0, likely: 1, sure: 2 };
  const LABEL: Record<IotaStrength, string> = { sure: "Sure", likely: "Likely", possible: "Possible" };

  async function loadStatus() {
    try {
      status = await app.api.getIotaStatus();
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    }
  }

  $effect(() => {
    void app.serverUrl;
    if (app.connected) untrack(() => void loadStatus());
  });

  async function update() {
    busy = "update";
    problem = message = null;
    try {
      status = await app.api.updateIota();
      message = `IOTA directory loaded: ${status.groups.toLocaleString("en-GB")} groups.`;
      if (list) await findThem();
    } catch (e) {
      problem = `${e instanceof Error ? e.message : String(e)}. You can download the files yourself and load them instead.`;
    } finally {
      busy = null;
    }
  }

  async function loadFiles(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const files = [...(input.files ?? [])];
    input.value = "";
    const groups = files.find((f) => /groups/i.test(f.name));
    const one = files.find((f) => /one_iota|matches/i.test(f.name));
    if (!groups || !one) {
      problem = "Choose both groups.json and dxcc_matches_one_iota.json (hold Ctrl to pick two).";
      return;
    }
    busy = "load";
    problem = message = null;
    try {
      status = await app.api.loadIota(await groups.text(), await one.text());
      message = `IOTA directory loaded: ${status.groups.toLocaleString("en-GB")} groups.`;
      if (list) await findThem();
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    } finally {
      busy = null;
    }
  }

  async function findThem() {
    busy = busy ?? "find";
    problem = null;
    try {
      const found = await app.api.getIotaSuggestions();
      list = found;
      chosen = Object.fromEntries(found.map((s) => [s.qso_id, s.candidates[0]?.refno ?? ""]));
      ticked = {};
      shown = 200;
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    } finally {
      if (busy === "find") busy = null;
    }
  }

  const best = (s: IotaSuggestion) => s.candidates[0]?.strength ?? "possible";
  const candidate = (s: IotaSuggestion) => s.candidates.find((c) => c.refno === chosen[s.qso_id]) ?? s.candidates[0];

  const counts = $derived.by(() => {
    const c: Record<IotaStrength, number> = { sure: 0, likely: 0, possible: 0 };
    for (const s of list ?? []) c[best(s)]++;
    return c;
  });

  const visible = $derived.by(() => {
    const q = find.trim().toUpperCase();
    return (list ?? []).filter(
      (s) =>
        RANK[best(s)] >= RANK[least] &&
        (!q ||
          s.callsign.includes(q) ||
          (s.country ?? "").toUpperCase().includes(q) ||
          s.candidates.some((c) => c.refno.includes(q) || c.name.toUpperCase().includes(q))),
    );
  });

  const tickedCount = $derived(Object.keys(ticked).length);

  function toggle(s: IotaSuggestion) {
    if (ticked[s.qso_id]) {
      const { [s.qso_id]: _, ...rest } = ticked;
      ticked = rest;
    } else {
      ticked = { ...ticked, [s.qso_id]: chosen[s.qso_id] ?? s.candidates[0].refno };
    }
  }

  function choose(s: IotaSuggestion, refno: string) {
    chosen = { ...chosen, [s.qso_id]: refno };
    if (ticked[s.qso_id]) ticked = { ...ticked, [s.qso_id]: refno };
  }

  /** Ticks every shown QSO whose best suggestion is at least `strength`. */
  function tickAll(strength: IotaStrength) {
    const next = { ...ticked };
    for (const s of visible) {
      if (RANK[best(s)] >= RANK[strength]) next[s.qso_id] = chosen[s.qso_id] ?? s.candidates[0].refno;
    }
    ticked = next;
  }

  async function apply() {
    const items = Object.entries(ticked).map(([id, refno]) => ({ qso_id: Number(id), refno }));
    if (items.length === 0) return;
    busy = "apply";
    problem = message = null;
    try {
      const r = await app.api.applyIota(items);
      message = `IOTA reference given to ${r.changed.toLocaleString("en-GB")} QSO${r.changed === 1 ? "" : "s"}.`;
      app.bumpLog();
      busy = null;
      await Promise.all([findThem(), loadStatus()]);
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    } finally {
      busy = null;
    }
  }

  async function dismiss(ids: number[]) {
    try {
      await app.api.dismissIota(ids);
      const gone = new Set(ids);
      list = (list ?? []).filter((s) => !gone.has(s.qso_id));
      const next = { ...ticked };
      for (const id of ids) delete next[id];
      ticked = next;
      await loadStatus();
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    }
  }

  async function undismiss() {
    try {
      await app.api.undismissIota();
      await Promise.all([findThem(), loadStatus()]);
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    }
  }
</script>

<section class="iota-finder">
  <h4>IOTA finder</h4>
  <p class="muted small">
    QSOs with no IOTA reference that may count for a group: from countries that are one IOTA group, QRZ.com's IOTA for
    the callsign, and the QSO's grid. Tick the ones that are right and apply them; nothing changes until you do.
  </p>

  <div class="iota-directory">
    {#if status && status.groups > 0}
      <span class="muted small">
        IOTA directory: {status.groups.toLocaleString("en-GB")} groups, loaded {status.updated_at?.slice(0, 10) ?? ""}.
      </span>
    {:else}
      <span class="small">The IOTA directory hasn't been loaded yet.</span>
    {/if}
    <button type="button" onclick={() => void update()} disabled={busy !== null || !app.connected}>
      {busy === "update" ? "Downloading…" : status?.groups ? "Update from the IOTA website" : "Download from the IOTA website"}
    </button>
    <label class="button-like">
      {busy === "load" ? "Loading…" : "Load files…"}
      <input type="file" accept=".json,application/json" multiple onchange={loadFiles} hidden disabled={busy !== null} />
    </label>
    {#if status && status.groups > 0}
      <button type="button" class="primary" onclick={() => void findThem()} disabled={busy !== null}>
        {busy === "find" ? "Looking…" : list ? "Look again" : "Find QSOs that may count"}
      </button>
    {/if}
  </div>

  {#if problem}<p class="banner error" role="alert">{problem}</p>{/if}
  {#if message}<p class="ok-text small" aria-live="polite">{message}</p>{/if}

  {#if list}
    {#if list.length === 0}
      <p class="muted">No QSOs without an IOTA reference look like they might count.</p>
    {:else}
      <div class="filters one-line">
        <div class="segmented" role="group" aria-label="How sure">
          <button aria-pressed={least === "sure"} onclick={() => (least = "sure")}>Sure {counts.sure.toLocaleString("en-GB")}</button>
          <button aria-pressed={least === "likely"} onclick={() => (least = "likely")}>Sure and likely {(counts.sure + counts.likely).toLocaleString("en-GB")}</button>
          <button aria-pressed={least === "possible"} onclick={() => (least = "possible")}>All {list.length.toLocaleString("en-GB")}</button>
        </div>
        <input type="search" class="award-find" bind:value={find} placeholder="Call, country or group…" aria-label="Find" />
      </div>
      <div class="iota-actions">
        <button type="button" onclick={() => tickAll("sure")}>Tick the sure ones</button>
        <button type="button" onclick={() => tickAll(least)}>Tick all shown</button>
        <button type="button" onclick={() => (ticked = {})} disabled={tickedCount === 0}>Untick all</button>
        <button type="button" class="primary" onclick={() => void apply()} disabled={tickedCount === 0 || busy !== null}>
          {busy === "apply" ? "Applying…" : `Apply to ${tickedCount.toLocaleString("en-GB")} ticked`}
        </button>
        <button type="button" onclick={() => void dismiss(Object.keys(ticked).map(Number))} disabled={tickedCount === 0}
          title="These QSOs don't count for IOTA: leave them out from now on">Not IOTA</button>
      </div>
      <div class="table-wrap award-table">
        <table class="log iota-table">
          <thead>
            <tr><th></th><th>Date</th><th>Callsign</th><th>Band</th><th>Mode</th><th>Country</th><th>Grid</th><th>IOTA group</th><th>Why</th></tr>
          </thead>
          <tbody>
            {#each visible.slice(0, shown) as s (s.qso_id)}
              {@const c = candidate(s)}
              <tr class:tint-confirmed={!!ticked[s.qso_id]}>
                <td><input type="checkbox" checked={!!ticked[s.qso_id]} onchange={() => toggle(s)} aria-label="Apply to {s.callsign} on {s.qso_date}" /></td>
                <td class="mono">{s.qso_date}</td>
                <td class="mono">{s.callsign}</td>
                <td>{s.band ?? ""}</td>
                <td>{s.mode}</td>
                <td>{s.country ?? ""}</td>
                <td class="mono">{s.grid ?? ""}</td>
                <td>
                  {#if s.candidates.length > 1}
                    <select value={chosen[s.qso_id]} onchange={(e) => choose(s, e.currentTarget.value)} aria-label="IOTA group for {s.callsign}">
                      {#each s.candidates as o (o.refno)}<option value={o.refno}>{o.refno} {o.name} ({LABEL[o.strength].toLowerCase()})</option>{/each}
                    </select>
                  {:else}
                    <span class="mono">{c.refno}</span> {c.name}
                  {/if}
                  <span class="iota-strength {c.strength}">{LABEL[c.strength]}</span>
                </td>
                <td class="small">
                  {c.reasons.join("; ")}{#if c.whitelist}<span class="muted"> · activations need IOTA's approval</span>{/if}
                  {#if c.comment}<div class="muted">{c.comment}</div>{/if}
                </td>
              </tr>
            {:else}
              <tr><td class="empty" colspan="9">Nothing to show.</td></tr>
            {/each}
          </tbody>
        </table>
      </div>
      {#if visible.length > shown}
        <p><button type="button" class="link" onclick={() => (shown += 500)}>Show more ({(visible.length - shown).toLocaleString("en-GB")} left)</button></p>
      {/if}
    {/if}
    {#if status && status.dismissed > 0}
      <p class="muted small">
        {status.dismissed.toLocaleString("en-GB")} QSO{status.dismissed === 1 ? " is" : "s are"} marked not IOTA and left out.
        <button type="button" class="link" onclick={() => void undismiss()}>Consider them again</button>
      </p>
    {/if}
  {/if}
  <p class="muted small">
    The IOTA directory is published by the IOTA programme for personal, non-commercial use, and is downloaded straight to
    this computer. QRZ.com's IOTA shows where a station is now, not necessarily where it was for your QSO, so check those
    against the date. <button type="button" class="link help-link" onclick={() => app.openHelp("16-awards-and-lotw", "the-iota-finder")}>More about the IOTA finder</button>
  </p>
</section>
