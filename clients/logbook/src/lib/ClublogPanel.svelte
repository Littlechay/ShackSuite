<!--
  Settings: Club Log. QSOs are uploaded to Club Log, and Club Log's log matches (the other
  station's log has the QSO too) are downloaded and marked in the log. Both can run by
  themselves in the background. Club Log's API needs a token the user makes on Club Log.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import { ApiError, type ClublogStatus, type ClublogTestResult } from "@shacksuite/ui";
  import { app } from "./state.svelte";
  import { AutoSave } from "./autosave.svelte";
  import SaveState from "./SaveState.svelte";

  let status = $state<ClublogStatus | null>(null);

  // The form. The token is never sent back, so its field starts empty: empty keeps it.
  let callsign = $state("");
  let token = $state("");
  let uploadSince = $state("");
  let autoUpload = $state(false);
  let autoDownload = $state(false);
  let dirty = $state(false);

  let problems = $state<string[]>([]);
  let saved = $state(false);
  let busy = $state(false);
  let test = $state<ClublogTestResult | null>(null);
  let testing = $state(false);
  let running = $state<"download" | "upload" | null>(null);
  let runMessage = $state<string | null>(null);

  function fill(s: ClublogStatus) {
    status = s;
    const c = s.settings;
    callsign = c.callsign;
    token = "";
    uploadSince = c.upload_since ?? "";
    autoUpload = c.auto_upload;
    autoDownload = c.auto_download;
    dirty = false;
  }

  async function load() {
    const api = app.api;
    try {
      const s = await api.getClublogStatus();
      if (api !== app.api) return;
      if (dirty) status = s;
      else fill(s);
    } catch (e) {
      problems = [e instanceof Error ? e.message : String(e)];
    }
  }

  $effect(() => {
    void app.serverUrl;
    void app.logVersion;
    if (app.connected) untrack(() => void load());
  });

  $effect(() => {
    if (!app.connected || !(status?.settings.auto_upload || status?.settings.auto_download)) return;
    const id = setInterval(() => void load(), 30_000);
    return () => clearInterval(id);
  });

  function edited() {
    dirty = true;
    saved = false;
    auto.edited();
  }

  async function save(event?: SubmitEvent, forget = false): Promise<boolean> {
    event?.preventDefault();
    // Edits made while this save runs are saved by the next one; the form is left alone.
    const at = auto.edits;
    busy = true;
    try {
      await app.api.putClublogSettings({
        callsign: callsign.trim(),
        token: forget ? "" : token.trim() || undefined,
        upload_since: uploadSince.trim() || undefined,
        auto_upload: autoUpload,
        auto_download: autoDownload,
      });
      if (auto.edits === at) {
        dirty = false;
        await load();
      }
      problems = [];
      saved = true;
      test = null;
      return true;
    } catch (e) {
      saved = false;
      problems = e instanceof ApiError ? e.message.split("; ") : [String(e)];
      return false;
    } finally {
      busy = false;
    }
  }

  const auto = new AutoSave(() => save());

  async function runTest() {
    // A change still in its box is saved first, so the test is of what you see.
    if (dirty) await auto.request();
    if (dirty || problems.length > 0) return;
    testing = true;
    test = null;
    try {
      test = await app.api.testClublog();
    } catch (e) {
      problems = [e instanceof Error ? e.message : String(e)];
    } finally {
      testing = false;
    }
  }

  const plural = (n: number, one: string, many = `${one}s`) => `${n.toLocaleString("en-GB")} ${n === 1 ? one : many}`;

  async function download(full = false) {
    running = "download";
    runMessage = null;
    try {
      const r = await app.api.downloadClublog(full);
      runMessage =
        r.confirmed > 0
          ? `${plural(r.confirmed, "new match", "new matches")} marked in the log.`
          : `No new matches (${plural(r.records, "match", "matches")} checked).`;
      if (r.not_in_log > 0) runMessage += ` ${plural(r.not_in_log, "match", "matches")} found nothing in the log.`;
      app.bumpLog();
    } catch (e) {
      runMessage = e instanceof Error ? e.message : String(e);
    } finally {
      running = null;
      await load();
    }
  }

  async function upload() {
    running = "upload";
    runMessage = null;
    try {
      const r = await app.api.uploadClublog();
      runMessage = r.qsos === 0 ? "Nothing was waiting." : `${plural(r.qsos, "QSO")} sent: ${r.message}.`;
      app.bumpLog();
    } catch (e) {
      runMessage = e instanceof Error ? e.message : String(e);
    } finally {
      running = null;
      await load();
    }
  }

  async function retry() {
    try {
      await app.api.retryClublog();
      await load();
    } catch (e) {
      problems = [e instanceof Error ? e.message : String(e)];
    }
  }

  const when = (iso: string | null | undefined) => (iso ? `${iso.slice(0, 10)} ${iso.slice(11, 16)} UTC` : "");
  const stationCall = $derived(app.station?.callsign ?? "");
</script>

<section class="panel" id="clublog-settings">
  <div class="panel-head"><h2>Club Log</h2></div>
  <form class="entry" onsubmit={auto.onsubmit} onchange={auto.onchange}>
    <fieldset>
      <legend>Your Club Log account</legend>
      <label>
        Callsign of the log
        <input class="mono" bind:value={callsign} oninput={edited} spellcheck="false" placeholder={stationCall || "Your callsign"} />
      </label>
      <label>
        API token
        <input type="password" class="mono" bind:value={token} oninput={edited} autocomplete="off" spellcheck="false"
          placeholder={status?.settings.has_token ? "Stored; paste to change" : "cl_…"} />
      </label>
      <p class="muted note wide">
        Make a token on Club Log under <strong>Settings</strong>, <strong>API</strong>: give it a label such as
        <em>Shack Suite</em>, choose <strong>Create token</strong> and copy it straight away, as Club Log shows it only
        once. A token made with <strong>Test mode</strong> ticked lets you try everything: Club Log checks the QSOs and
        stores nothing. The callsign must be one on the token's account.
        {#if status?.settings.has_token}
          <button type="button" class="link" onclick={() => void save(undefined, true)}>Forget the token</button>
        {/if}
      </p>
    </fieldset>

    <fieldset>
      <legend>Upload and matches</legend>
      <label>
        Upload QSOs made on or after
        <input class="mono" bind:value={uploadSince} oninput={edited} placeholder="YYYY-MM-DD" />
      </label>
      <label class="check wide">
        <input type="checkbox" bind:checked={autoUpload} onchange={edited} />
        Upload new QSOs to Club Log by themselves (a minute after logging, and every 15 minutes)
      </label>
      <label class="check wide">
        <input type="checkbox" bind:checked={autoDownload} onchange={edited} />
        Download new matches every few hours
      </label>
      <p class="muted note wide">
        Only QSOs made as {callsign || "the log's callsign"} (or with no callsign recorded) are sent, from the date above.
        Switching upload on for the first time starts from today unless you choose an earlier date. A <em>match</em> is a
        QSO Club Log has found in the other station's log too: it's marked in your log, and counts as a confirmation
        if you tick <strong>Club Log</strong> under <strong>Counts</strong>.
      </p>
    </fieldset>

    <div class="actions">
      <button type="button" onclick={runTest} disabled={testing || !app.connected}>
        {testing ? "Checking…" : "Check token"}
      </button>
      <SaveState {auto} />
    </div>

    {#if test}
      <ul class="check-results">
        <li class:ok-text={test.ok} class:error-text={!test.ok}>{test.ok ? "✓" : "✕"} {test.message}</li>
      </ul>
    {/if}

    {#if problems.length > 0}
      <div class="banner error" role="alert">
        <ul>{#each problems as p, i (i)}<li>{p}</li>{/each}</ul>
      </div>
    {/if}
  </form>

  {#if status}
    <div class="sync-status">
      <h3>Now</h3>
      <p>
        {status.uploaded.toLocaleString("en-GB")} QSOs uploaded to Club Log;
        {status.matched.toLocaleString("en-GB")} matched;
        {status.pending_upload.toLocaleString("en-GB")} to upload{status.settings.upload_since ? ` (from ${status.settings.upload_since})` : ""}.
      </p>
      <p>
        <button type="button" onclick={() => void download()} disabled={running !== null || !status.settings.has_token || dirty}>
          {running === "download" ? "Downloading…" : "Download matches now"}
        </button>
        <button type="button" onclick={() => void upload()} disabled={running !== null || !status.settings.has_token || !status.settings.upload_since || dirty}
          title={status.settings.upload_since ? "" : "Set the date to upload from first"}>
          {running === "upload" ? "Uploading…" : "Upload now"}
        </button>
        <button type="button" class="link" onclick={() => void download(true)} disabled={running !== null || !status.settings.has_token || dirty}
          title="Ask Club Log for every match again, not just new ones">Download everything again</button>
      </p>
      {#if runMessage}<p class="muted" aria-live="polite">{runMessage}</p>{/if}
      {#if status.last_download}
        <p class="muted small">
          Last download {when(status.last_download.at)}: {status.last_download.confirmed} new,
          {status.last_download.records} checked.
        </p>
      {/if}
      {#if status.last_upload}
        <p class="muted small">Last upload {when(status.last_upload.at)}: {status.last_upload.message}.</p>
        {#if status.last_upload.warnings.length > 0}
          <details>
            <summary>What Club Log said</summary>
            <ul class="small">{#each status.last_upload.warnings as w, i (i)}<li>{w}</li>{/each}</ul>
          </details>
        {/if}
      {/if}
      {#if status.last_error}<p class="banner error">Last run stopped: {status.last_error}</p>{/if}
      {#if status.last_reply}
        <details>
          <summary>Club Log's last answer that couldn't be read</summary>
          <p class="muted small">If this keeps happening, copy it and pass it on: it shows what Club Log sent.</p>
          <pre class="mono small">{status.last_reply}</pre>
        </details>
      {/if}
      {#if status.failed.length > 0}
        <details>
          <summary>QSOs Club Log refused ({status.failed.length})</summary>
          <p class="muted small">
            They aren't sent again until you change them, or choose
            <button type="button" class="link" onclick={() => void retry()}>Try them all again</button>.
          </p>
          <ul class="mono small">
            {#each status.failed as f (f.qso_id)}<li>{f.callsign} {f.qso_date} {f.time_on.slice(0, 5)}: {f.error}</li>{/each}
          </ul>
        </details>
      {/if}
      {#if status.last_download && status.last_download.unmatched.length > 0}
        <details>
          <summary>Matches that found nothing in the log ({status.last_download.not_in_log})</summary>
          <p class="muted small">Usually a time, band or callsign logged differently. Fix the QSO and download everything again.</p>
          <ul class="mono small">{#each status.last_download.unmatched as u, i (i)}<li>{u}</li>{/each}</ul>
        </details>
      {/if}
    </div>
  {/if}
  <p class="muted note">
    The token is stored encrypted, with a key kept only on this computer, and is never shown again.
    <button type="button" class="link help-link" onclick={() => app.openHelp("16-awards-and-lotw", "club-log")}>More about Club Log</button>
  </p>
</section>
