<!--
  Settings: background QRZ.com work. Automatic lookups of stations heard or spotted, the
  regular download of confirmations, and the one-off fix for countries taken from QSL
  addresses. The server does the work; this panel switches it on and shows how it is going.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import type { QrzAutomation, QrzJobsStatus } from "@shacksuite/ui";
  import { app } from "./state.svelte";

  let jobs = $state<QrzJobsStatus | null>(null);
  let problem = $state<string | null>(null);
  let busy = $state(false);

  async function load() {
    const api = app.api;
    try {
      const j = await api.getQrzJobs();
      if (api === app.api) jobs = j;
      problem = null;
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    }
  }

  $effect(() => {
    void app.serverUrl;
    if (app.connected) untrack(() => void load());
  });

  // While something runs, follow it; otherwise check now and then for the background work.
  const running = $derived(!!jobs && (jobs.country_fix.running || jobs.confirmations.running));
  $effect(() => {
    if (!app.connected) return;
    const every = running ? 1500 : 15_000;
    const timer = setInterval(() => void load(), every);
    return () => clearInterval(timer);
  });

  async function act(f: () => Promise<unknown>) {
    busy = true;
    try {
      await f();
      await load();
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  function setAutomation(change: Partial<QrzAutomation>) {
    if (!jobs) return;
    const next = { ...jobs.automation, ...change };
    void act(() => app.api.putQrzAutomation(next));
  }

  function when(iso: string | null | undefined): string {
    if (!iso) return "";
    const d = new Date(iso);
    return Number.isNaN(d.getTime()) ? iso : `${d.toISOString().slice(0, 16).replace("T", " ")} UTC`;
  }

  /** Roughly how long the rest of the fix will take, at one lookup a second at most. */
  function remaining(total: number, done: number): string {
    const left = Math.max(0, total - done);
    if (left < 90) return `about ${left} seconds`;
    const minutes = Math.round(left / 60);
    return minutes < 90 ? `up to ${minutes} minutes` : `up to ${(left / 3600).toFixed(1)} hours`;
  }
</script>

<section class="panel">
  <div class="panel-head"><h2>QRZ.com: background work</h2></div>
  <p class="muted note">
    These use your QRZ.com subscription in the background, on the server, and carry on with the Logbook closed. Lookups
    are made at most one a second, and answers are kept for 30 days, so nothing is asked twice.
    <button class="link help-link" onclick={() => app.openHelp("10-qrz", "background-work")}>More on this</button>
  </p>
  {#if problem}<p class="banner error" role="alert">{problem}</p>{/if}

  {#if jobs}
    {@const fix = jobs.country_fix}
    {@const c = jobs.confirmations}
    <h3>Look up stations on the air</h3>
    <label class="check">
      <input
        type="checkbox"
        checked={jobs.automation.auto_lookup}
        disabled={busy}
        onchange={(e) => setAutomation({ auto_lookup: e.currentTarget.checked })}
      />
      Look up stations heard in WSJT-X or spotted on the cluster that may be new for an award, and stations in the USA
    </label>
    <p class="muted note">
      This finds a station's state (for WAS), its exact zones and its grid square, which a decode or spot doesn't carry,
      so its tags and colour are right the next time it is heard.
      {#if jobs.automation.auto_lookup}
        {jobs.auto_lookup.done} looked up since the server started{jobs.auto_lookup.last
          ? `, the last ${jobs.auto_lookup.last}`
          : ""}; {jobs.auto_lookup.queued} waiting.
      {/if}
    </p>

    <h3>Confirmations</h3>
    <label class="check">
      <input
        type="checkbox"
        checked={jobs.automation.download_confirmations}
        disabled={busy}
        onchange={(e) => setAutomation({ download_confirmations: e.currentTarget.checked })}
      />
      Download confirmations from my QRZ logbook every 6 hours
    </label>
    <p class="muted note">
      QSOs in this log that are confirmed on QRZ are marked so. QSOs only on QRZ are not added. Whether QRZ
      confirmations count for awards is chosen under Awards.
    </p>
    <div class="row-actions">
      <button disabled={busy || c.running} onclick={() => void act(() => app.api.downloadQrzConfirmations())}>
        {c.running ? "Downloading…" : "Download now"}
      </button>
      {#if c.last_result}
        <span class:error-text={c.last_failed} class:muted={!c.last_failed}>
          {when(c.last_run)}: {c.last_result}
        </span>
      {/if}
    </div>

    <h3>Fix countries taken from QSL addresses</h3>
    <p class="muted note">
      Lookups before 5 December 2026 filled in the country of a station's QSL address instead of its callsign's, so a
      DXpedition with a QSL manager abroad (5W1SA as Japan) or a Hawaiian station (as United States) may have the wrong
      country in the log. This looks up every callsign in the log and corrects QSOs that have the address's country
      where it differs from the callsign's. Nothing else is changed, and a country you typed differently is left
      alone.
    </p>
    <div class="row-actions">
      {#if fix.running}
        <button disabled={busy} onclick={() => void act(() => app.api.cancelCountryFix())}>Stop</button>
        <progress max={fix.total} value={fix.done}></progress>
        <span>
          {fix.done} of {fix.total} callsigns checked, {fix.changed_qsos} QSOs corrected; {remaining(fix.total, fix.done)}
          left
        </span>
      {:else}
        <button disabled={busy} onclick={() => void act(() => app.api.startCountryFix())}>
          {fix.started_at ? "Run it again" : "Check the log"}
        </button>
        {#if fix.message}<span class="muted">{when(fix.finished_at)}: {fix.message}</span>{/if}
      {/if}
    </div>
    {#if fix.not_found || fix.failed}
      <p class="muted note">
        {fix.not_found} callsigns not on QRZ{fix.failed ? `, ${fix.failed} couldn't be looked up` : ""}.
      </p>
    {/if}
    {#if fix.changes.length}
      <details class="fix-changes">
        <summary>{fix.changes.length} callsigns corrected</summary>
        <table class="log compact">
          <thead><tr><th>Callsign</th><th>Was</th><th>Now</th><th>QSOs</th></tr></thead>
          <tbody>
            {#each fix.changes as ch (ch.call)}
              <tr><td class="call">{ch.call}</td><td>{ch.from}</td><td>{ch.to}</td><td class="num">{ch.qsos}</td></tr>
            {/each}
          </tbody>
        </table>
      </details>
    {/if}
  {:else if !problem}
    <p class="muted">Loading…</p>
  {/if}
</section>
