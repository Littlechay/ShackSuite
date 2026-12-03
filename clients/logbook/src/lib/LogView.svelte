<script lang="ts">
  import type { Qso, QsoList } from "@shacksuite/ui";
  import { app } from "./state.svelte";

  const PAGE_SIZE = 50;

  let page = $state(0);
  let list = $state<QsoList | null>(null);
  let error = $state<string | null>(null);
  let expanded = $state<number | null>(null);

  $effect(() => {
    const api = app.api;
    const offset = page * PAGE_SIZE;
    void app.logVersion; // reload when the log changes
    let cancelled = false;
    api
      .listQsos(PAGE_SIZE, offset)
      .then((result) => {
        if (cancelled) return;
        list = result;
        error = null;
      })
      .catch((e: unknown) => {
        if (!cancelled) error = e instanceof Error ? e.message : String(e);
      });
    return () => {
      cancelled = true;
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
          {#if list.total === 0}No QSOs yet{:else}{first}–{last} of {list.total}{/if}
        {/if}
      </span>
      <button onclick={() => (page -= 1)} disabled={page === 0} aria-label="Newer QSOs">‹ Newer</button>
      <button onclick={() => (page += 1)} disabled={page + 1 >= pageCount} aria-label="Older QSOs">Older ›</button>
      <button onclick={() => app.bumpLog()}>Refresh</button>
    </div>
  </div>

  {#if error && !list}
    <p class="muted">Couldn't load the log: {error}</p>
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
