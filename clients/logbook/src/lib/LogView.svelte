<script lang="ts">
  import {
    ApiError,
    compareWithLookup,
    lookupChanges,
    qsoFilterActive,
    type LookupComparison,
    type LookupField,
    type Qso,
    type QsoList,
  } from "@shacksuite/ui";
  import { app } from "./state.svelte";
  import { logFilter } from "./logFilter.svelte";

  const BANDS = ["160m", "80m", "60m", "40m", "30m", "20m", "17m", "15m", "12m", "10m", "6m", "4m", "2m", "70cm", "23cm"];
  const MODES = ["SSB", "CW", "FT8", "FT4", "RTTY", "PSK31", "JS8", "AM", "FM", "DIGITALVOICE"];

  const PAGE_SIZE = 50;

  let page = $state(0);
  let list = $state<QsoList | null>(null);
  let error = $state<string | null>(null);
  let expanded = $state<number | null>(null);
  let confirming = $state<number | null>(null);
  let actionError = $state<string | null>(null);

  // Looking an open QSO up on QRZ.com.
  type Lookup =
    | { id: number; state: "looking" }
    | { id: number; state: "review"; comparison: LookupComparison; useQrz: Set<LookupField>; stale: boolean }
    | { id: number; state: "saving"; comparison: LookupComparison; useQrz: Set<LookupField>; stale: boolean }
    | { id: number; state: "done"; message: string; error?: boolean; settings?: boolean };
  let lookup = $state<Lookup | null>(null);

  /** A field's label as it reads mid-sentence. */
  const word = (label: string) => (/^[A-Z]{2,}/.test(label) ? label : label.toLowerCase());
  const listed = (names: string[]) =>
    names.length <= 1 ? (names[0] ?? "") : `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`;

  async function lookUp(q: Qso) {
    lookup = { id: q.id, state: "looking" };
    try {
      const info = await app.api.lookupCallsign(q.callsign ?? "");
      if (lookup?.id !== q.id) return;
      const comparison = compareWithLookup(q, info);
      const older = info.stale ? " (from an older saved answer: QRZ.com couldn't be reached)" : "";
      if (comparison.fills.length === 0 && comparison.conflicts.length === 0) {
        lookup = { id: q.id, state: "done", message: `This QSO already agrees with QRZ.com${older}.` };
      } else if (comparison.conflicts.length === 0) {
        await save(q, comparison, new Set(), info.stale === true);
      } else {
        lookup = { id: q.id, state: "review", comparison, useQrz: new Set(), stale: info.stale === true };
      }
    } catch (e) {
      if (lookup?.id !== q.id) return;
      const status = e instanceof ApiError ? e.status : 0;
      lookup =
        status === 404
          ? { id: q.id, state: "done", message: `QRZ.com has no record of ${q.callsign}.` }
          : status === 409
            ? { id: q.id, state: "done", message: "QRZ.com lookups aren't set up.", settings: true }
            : { id: q.id, state: "done", message: e instanceof Error ? e.message : String(e), error: true };
    }
  }

  function choose(field: LookupField, fromQrz: boolean) {
    if (lookup?.state !== "review") return;
    const next = new Set(lookup.useQrz);
    if (fromQrz) next.add(field);
    else next.delete(field);
    lookup = { ...lookup, useQrz: next };
  }

  async function save(q: Qso, comparison: LookupComparison, useQrz: Set<LookupField>, stale: boolean) {
    const changes = lookupChanges(comparison, useQrz);
    const names = [
      ...comparison.fills.map((d) => d.label),
      ...comparison.conflicts.filter((d) => useQrz.has(d.field)).map((d) => d.label),
    ];
    if (names.length === 0) {
      lookup = { id: q.id, state: "done", message: "Nothing changed: the log's details were kept." };
      return;
    }
    lookup = { id: q.id, state: "saving", comparison, useQrz, stale };
    try {
      await app.api.updateQso(q.id, changes);
      lookup = {
        id: q.id,
        state: "done",
        message: `Updated ${listed(names.map(word))} from QRZ.com${stale ? " (an older saved answer: QRZ.com couldn't be reached)" : ""}.`,
      };
      app.bumpLog();
    } catch (e) {
      lookup = { id: q.id, state: "done", message: e instanceof Error ? e.message : String(e), error: true };
    }
  }

  async function remove(q: Qso) {
    actionError = null;
    try {
      await app.api.deleteQso(q.id);
      confirming = null;
      expanded = null;
      app.bumpLog();
    } catch (e) {
      actionError = e instanceof Error ? e.message : String(e);
    }
  }

  const filter = $derived(logFilter.value);
  const filtering = $derived(qsoFilterActive(filter));
  /** How many QSOs the log holds in all (an older server sends only the page's total). */
  const logTotal = $derived(list?.log_total ?? list?.total ?? 0);
  const filterKey = $derived(JSON.stringify(filter));

  // A new filter starts again at the newest page.
  let lastKey = "";
  $effect(() => {
    if (filterKey !== lastKey) {
      lastKey = filterKey;
      page = 0;
    }
  });

  $effect(() => {
    const api = app.api;
    const offset = page * PAGE_SIZE;
    const wanted = filter;
    void app.logVersion; // reload when the log changes
    let cancelled = false;
    // Typing in a filter box waits for a pause.
    const wait = setTimeout(() => {
      api
        .listQsos(PAGE_SIZE, offset, wanted)
        .then((result) => {
          if (cancelled) return;
          list = result;
          error = null;
        })
        .catch((e: unknown) => {
          if (!cancelled) error = e instanceof Error ? e.message : String(e);
        });
    }, list ? 200 : 0);
    return () => {
      cancelled = true;
      clearTimeout(wait);
    };
  });

  const pageCount = $derived(list ? Math.max(1, Math.ceil(list.total / PAGE_SIZE)) : 1);
  const first = $derived(list && list.total > 0 ? page * PAGE_SIZE + 1 : 0);
  const last = $derived(list ? page * PAGE_SIZE + list.items.length : 0);

  // If the log shrank, don't strand the user on an empty page.
  $effect(() => {
    if (list && page > 0 && list.items.length === 0) page = pageCount - 1;
  });

  function trimTime(t: string | null | undefined): string {
    return t ? t.slice(0, 5) : "";
  }

  function details(q: Qso): Array<[string, string]> {
    const rows: Array<[string, string]> = [];
    for (const [key, value] of Object.entries(q)) {
      if (value === null || value === undefined || value === "") continue;
      if (key === "extra_fields" && typeof value === "object") {
        for (const [name, text] of Object.entries(value)) rows.push([name, String(text)]);
      } else {
        rows.push([key, String(value)]);
      }
    }
    return rows;
  }
</script>

<section class="panel">
  <div class="panel-head">
    <h2>Log</h2>
    <div class="pager">
      <span class="muted">
        {#if list}
          {#if logTotal === 0}
            No QSOs yet
          {:else if filtering}
            {#if list.total === 0}None of {logTotal} match{:else}{first}–{last} of {list.total} matching ({logTotal} in the log){/if}
          {:else}
            {first}–{last} of {list.total}
          {/if}
        {/if}
      </span>
      <button onclick={() => (page -= 1)} disabled={page === 0} aria-label="Newer QSOs">‹ Newer</button>
      <button onclick={() => (page += 1)} disabled={page + 1 >= pageCount} aria-label="Older QSOs">Older ›</button>
      <button onclick={() => app.bumpLog()}>Refresh</button>
    </div>
  </div>

  {#if list && logTotal > 0}
    <form class="filters log-filters" onsubmit={(e) => e.preventDefault()} aria-label="Filter the log">
      <label class="inline">
        Callsign
        <input class="mono narrow-ish" bind:value={logFilter.call} placeholder="VK*" autocomplete="off" spellcheck="false" />
      </label>
      <label class="inline">
        Band
        <select bind:value={logFilter.band}>
          <option value="">Any</option>
          {#each BANDS as b (b)}<option value={b}>{b}</option>{/each}
        </select>
      </label>
      <label class="inline">
        Mode
        <select bind:value={logFilter.mode}>
          <option value="">Any</option>
          {#each MODES as m (m)}<option value={m}>{m}</option>{/each}
        </select>
      </label>
      <label class="inline">
        From
        <input type="date" bind:value={logFilter.from} />
      </label>
      <label class="inline">
        To
        <input type="date" bind:value={logFilter.to} />
      </label>
      <label class="inline">
        Country
        <input class="narrow-ish" bind:value={logFilter.country} placeholder="Japan" autocomplete="off" />
      </label>
      <label class="inline">
        Confirmed
        <select bind:value={logFilter.confirmed}>
          <option value="">Either</option>
          <option value="yes">Confirmed</option>
          <option value="no">Not confirmed</option>
        </select>
      </label>
      <label class="inline">
        Search
        <input type="search" bind:value={logFilter.text} placeholder="name, QTH, comment, park…" autocomplete="off" />
      </label>
      {#if filtering}<button type="button" onclick={() => logFilter.clear()}>Clear filters</button>{/if}
    </form>
  {/if}

  {#if error && !list}
    <p class="muted">Couldn't load the log: {error}</p>
  {:else if list && logTotal > 0 && list.total === 0}
    <p class="empty">
      No QSOs match these filters.
      <button class="link" onclick={() => logFilter.clear()}>Clear filters</button>
    </p>
  {:else if list && list.total === 0}
    <p class="empty">
      The log is empty. Add a contact under <strong>New QSO</strong>, or bring in an existing log
      under <strong>Import / Export</strong>.
    </p>
  {:else if list}
    <div class="table-wrap">
      <table class="log">
        <thead>
          <tr>
            <th>Date (UTC)</th>
            <th>Time</th>
            <th>Callsign</th>
            <th>Band</th>
            <th class="num">MHz</th>
            <th>Mode</th>
            <th>Sent</th>
            <th>Rcvd</th>
            <th>Name</th>
            <th>QTH</th>
            <th>Grid</th>
            <th>Country</th>
          </tr>
        </thead>
        <tbody>
          {#each list.items as q (q.id)}
            <tr
              class:open={expanded === q.id}
              onclick={() => (expanded = expanded === q.id ? null : q.id)}
              onkeydown={(e) => {
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  expanded = expanded === q.id ? null : q.id;
                }
              }}
              tabindex="0"
              aria-expanded={expanded === q.id}
            >
              <td class="mono">{q.qso_date}</td>
              <td class="mono">{trimTime(q.time_on)}</td>
              <td class="mono call">{q.callsign}</td>
              <td>{q.band ?? ""}</td>
              <td class="mono num">{q.freq ?? ""}</td>
              <td>{q.submode ?? q.mode}</td>
              <td class="mono">{q.rst_sent ?? ""}</td>
              <td class="mono">{q.rst_rcvd ?? ""}</td>
              <td>{q.name ?? ""}</td>
              <td>{q.qth ?? ""}</td>
              <td class="mono">{q.grid ?? ""}</td>
              <td>{q.country ?? ""}</td>
            </tr>
            {#if expanded === q.id}
              <tr class="detail">
                <td colspan="12">
                  <div class="row-actions">
                    <button onclick={() => app.editQso(q)}>Edit</button>
                    <button
                      onclick={() => void lookUp(q)}
                      disabled={lookup?.id === q.id && (lookup.state === "looking" || lookup.state === "saving")}
                      title="Fill in details this QSO lacks from QRZ.com, and choose where they disagree"
                    >
                      {lookup?.id === q.id && lookup.state === "looking" ? "Looking up…" : "Look up on QRZ"}
                    </button>
                    {#if confirming === q.id}
                      <span>Delete the QSO with {q.callsign}?</span>
                      <button class="danger" onclick={() => remove(q)}>Yes, delete</button>
                      <button onclick={() => (confirming = null)}>Keep it</button>
                    {:else}
                      <button onclick={() => (confirming = q.id)}>Delete</button>
                    {/if}
                    {#if actionError}<span class="error-text">{actionError}</span>{/if}
                  </div>
                  {#if lookup?.id === q.id && (lookup.state === "review" || lookup.state === "saving")}
                    {@const l = lookup}
                    <div class="lookup-review">
                      <p>
                        <strong>QRZ.com disagrees with the log.</strong> Choose which to keep for each.
                        QRZ.com shows the station's details today, which may not be where it was when you
                        worked it.{#if l.stale} This is an older saved answer: QRZ.com couldn't be reached.{/if}
                      </p>
                      <table class="choices">
                        <thead><tr><th></th><th>In the log</th><th>On QRZ.com</th></tr></thead>
                        <tbody>
                          {#each l.comparison.conflicts as d (d.field)}
                            <tr>
                              <th scope="row">{d.label}</th>
                              <td>
                                <label class="pick">
                                  <input type="radio" name="pick-{q.id}-{d.field}" checked={!l.useQrz.has(d.field)}
                                    onchange={() => choose(d.field, false)} disabled={l.state === "saving"} />
                                  <span class:mono={d.field === "grid"}>{d.log}</span>
                                </label>
                              </td>
                              <td>
                                <label class="pick">
                                  <input type="radio" name="pick-{q.id}-{d.field}" checked={l.useQrz.has(d.field)}
                                    onchange={() => choose(d.field, true)} disabled={l.state === "saving"} />
                                  <span class:mono={d.field === "grid"}>{d.qrz}</span>
                                </label>
                              </td>
                            </tr>
                          {/each}
                        </tbody>
                      </table>
                      {#if l.comparison.fills.length > 0}
                        <p class="muted">
                          Also filled in, as the log has none:
                          {#each l.comparison.fills as d, i (d.field)}{i > 0 ? ", " : ""}{d.label} <span class:mono={d.field === "grid"}>{d.qrz}</span>{/each}.
                        </p>
                      {/if}
                      <div class="row-actions">
                        <button class="primary" disabled={l.state === "saving"}
                          onclick={() => void save(q, l.comparison, l.useQrz, l.stale)}>
                          {l.state === "saving" ? "Saving…" : "Save"}
                        </button>
                        <button onclick={() => (lookup = null)} disabled={l.state === "saving"}>Cancel</button>
                      </div>
                    </div>
                  {:else if lookup?.id === q.id && lookup.state === "done"}
                    <p class="lookup-result" class:error-text={lookup.error} aria-live="polite">
                      {lookup.message}
                      {#if lookup.settings}
                        Enter your QRZ.com login in
                        <button class="link" onclick={() => (app.tab = "settings")}>Settings</button>.
                      {/if}
                    </p>
                  {/if}
                  <dl>
                    {#each details(q) as [key, value] (key)}
                      <div>
                        <dt>{key}</dt>
                        <dd class="mono">{value}</dd>
                      </div>
                    {/each}
                  </dl>
                </td>
              </tr>
            {/if}
          {/each}
        </tbody>
      </table>
    </div>
  {:else}
    <p class="muted">Loading…</p>
  {/if}
</section>
