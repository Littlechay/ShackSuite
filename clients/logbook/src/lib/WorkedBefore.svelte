<script lang="ts">
  // Earlier QSOs with the station, one line each, newest first, with the confirmations each
  // has. A QSO today on the same band and mode is flagged as a duplicate.
  import { confirmedBy, isDupe, utcDate, type Qso } from "@shacksuite/ui";

  let {
    call,
    contacts,
    band,
    mode,
    loading = false,
  }: {
    call: string;
    contacts: Qso[];
    band: string;
    mode: string;
    loading?: boolean;
  } = $props();

  const today = $derived(utcDate());
  const dupe = $derived(isDupe(contacts, band, mode, today));
  const sameSlot = (q: Qso) => (q.band ?? "") === band && (q.mode ?? "").toUpperCase() === mode.toUpperCase();
</script>

<section class="worked-before" aria-label="Worked before">
  <header>
    <h3>Worked before</h3>
    {#if call}
      <span class="muted">
        {#if loading}
          looking…
        {:else if contacts.length === 0}
          {call} isn't in the log
        {:else}
          {contacts.length === 1 ? "1 QSO" : `${contacts.length} QSOs`} with <span class="mono">{call}</span>
        {/if}
      </span>
      {#if dupe}<span class="dupe-tag" title="Already worked today on {band} {mode}">Dupe: {band} {mode} today</span>{/if}
    {/if}
  </header>
  {#if contacts.length > 0}
    <div class="wb-scroll">
      <table class="wb-table">
        <thead>
          <tr>
            <th>Date</th><th>UTC</th><th>Band</th><th>Mode</th><th>Sent</th><th>Rcvd</th><th>Name</th><th>Grid</th><th>Confirmed</th>
          </tr>
        </thead>
        <tbody>
          {#each contacts as q (q.id)}
            {@const cfm = confirmedBy(q)}
            <tr class:same={sameSlot(q)}>
              <td class="mono">{q.qso_date}</td>
              <td class="mono">{(q.time_on ?? "").slice(0, 5)}</td>
              <td>{q.band ?? ""}</td>
              <td>{q.submode && q.mode === "MFSK" ? q.submode : q.mode}</td>
              <td class="mono">{q.rst_sent ?? ""}</td>
              <td class="mono">{q.rst_rcvd ?? ""}</td>
              <td class="wb-name">{q.name ?? ""}</td>
              <td class="mono">{q.grid ?? ""}</td>
              <td>{#if cfm.length}<span class="ok-text">✓</span> {cfm.join(", ")}{:else}<span class="muted">—</span>{/if}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {:else if !call}
    <p class="muted small">Earlier QSOs with the station appear here as you type its callsign.</p>
  {/if}
</section>
