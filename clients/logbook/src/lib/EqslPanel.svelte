<!--
  Settings: eQSL.cc. QSOs are uploaded to eQSL, and the eQSLs other stations send are
  downloaded from the inbox and matched to the log. Both can run by themselves in the
  background.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import { ApiError, type EqslStatus, type EqslTestResult } from "@shacksuite/ui";
  import { app } from "./state.svelte";
  import { AutoSave } from "./autosave.svelte";
  import SaveState from "./SaveState.svelte";

  let status = $state<EqslStatus | null>(null);

  // The form. The password is never sent back, so its field starts empty: empty keeps it.
  let username = $state("");
  let password = $state("");
  let nickname = $state("");
  let uploadCall = $state("");
  let uploadSince = $state("");
  let autoUpload = $state(false);
  let autoDownload = $state(false);
  let dirty = $state(false);

  let problems = $state<string[]>([]);
  let saved = $state(false);
  let busy = $state(false);
  let test = $state<EqslTestResult | null>(null);
  let testing = $state(false);
  let running = $state<"download" | "upload" | null>(null);
  let runMessage = $state<string | null>(null);

  function fill(s: EqslStatus) {
    status = s;
    const c = s.settings;
    username = c.username;
    password = "";
    nickname = c.qth_nickname;
    uploadCall = c.upload_callsign;
    uploadSince = c.upload_since ?? "";
    autoUpload = c.auto_upload;
    autoDownload = c.auto_download;
    dirty = false;
  }

  async function load() {
    const api = app.api;
    try {
      const s = await api.getEqslStatus();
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

  // While it runs in the background, keep the status fresh.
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
      await app.api.putEqslSettings({
        username: username.trim(),
        password: forget ? "" : password || undefined,
        qth_nickname: nickname.trim(),
        upload_callsign: uploadCall.trim(),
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
      test = await app.api.testEqsl();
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
      const r = await app.api.downloadEqsl(full);
      runMessage =
        r.confirmed > 0
          ? `${plural(r.confirmed, "new eQSL")} matched to the log.`
          : `No new eQSLs (${plural(r.records, "card")} checked).`;
      if (r.not_in_log > 0) runMessage += ` ${plural(r.not_in_log, "eQSL")} matched nothing in the log.`;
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
      const r = await app.api.uploadEqsl();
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
      await app.api.retryEqsl();
      await load();
    } catch (e) {
      problems = [e instanceof Error ? e.message : String(e)];
    }
  }

  const when = (iso: string | null | undefined) => (iso ? `${iso.slice(0, 10)} ${iso.slice(11, 16)} UTC` : "");
  const stationCall = $derived(app.station?.callsign ?? "");
</script>

<section class="panel" id="eqsl-settings">
  <div class="panel-head"><h2>eQSL</h2></div>
  <form class="entry" onsubmit={auto.onsubmit} onchange={auto.onchange}>
    <fieldset>
      <legend>Your eQSL account</legend>
      <label>
        eQSL username
        <input class="mono" bind:value={username} oninput={edited} autocomplete="username" spellcheck="false"
          placeholder={stationCall || "Your callsign"} />
      </label>
      <label>
        eQSL password
        <input type="password" bind:value={password} oninput={edited} autocomplete="current-password"
          placeholder={status?.settings.has_password ? "Stored; type to change" : "The eQSL website password"} />
      </label>
      <label>
        QTH nickname
        <input bind:value={nickname} oninput={edited} spellcheck="false" placeholder="Only if you have more than one" />
      </label>
      <label class="check wide">
        <input type="checkbox" bind:checked={autoDownload} onchange={edited} />
        Download new eQSLs every few hours
      </label>
      <p class="muted note wide">
        The QTH nickname is only needed when your eQSL account has more than one location for the same callsign:
        give the one these QSOs belong to, exactly as on eQSL. Each eQSL received is matched to the QSO in your log
        (same callsign, band and mode, within 30 minutes), marked received, and gives the QSO the sender's grid if
        the log has none. Nothing is added to the log.
        {#if status?.settings.has_password}
          <button type="button" class="link" onclick={() => void save(undefined, true)}>Forget the password</button>
        {/if}
      </p>
    </fieldset>

    <fieldset>
      <legend>Upload</legend>
      <label>
        Upload QSOs made as
        <input class="mono" bind:value={uploadCall} oninput={edited} spellcheck="false"
          placeholder={username || stationCall || "Your callsign"} />
      </label>
      <label>
        Upload QSOs made on or after
        <input class="mono" bind:value={uploadSince} oninput={edited} placeholder="YYYY-MM-DD" />
      </label>
      <label class="check wide">
        <input type="checkbox" bind:checked={autoUpload} onchange={edited} />
        Upload new QSOs to eQSL by themselves (a minute after logging, and every 15 minutes)
      </label>
      <p class="muted note wide">
        Only QSOs made as {uploadCall || username || "your eQSL callsign"} (or with no callsign recorded) are sent, from
        the date above. Switching upload on for the first time starts from today unless you choose an earlier date.
        QSOs eQSL already has are simply marked uploaded.
      </p>
    </fieldset>

    <div class="actions">
      <button type="button" onclick={runTest} disabled={testing || !app.connected}>
        {testing ? "Checking…" : "Check login"}
      </button>
      <SaveState {auto} />
    </div>

    {#if test}
      <ul class="check-results">
        <li class:ok-text={test.login_ok} class:error-text={!test.login_ok}>{test.login_ok ? "✓" : "✕"} Login: {test.login_message}</li>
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
        {status.confirmed.toLocaleString("en-GB")} QSOs with an eQSL received;
        {status.awaiting_confirmation.toLocaleString("en-GB")} uploaded and waiting;
        {status.pending_upload.toLocaleString("en-GB")} to upload{status.settings.upload_since ? ` (from ${status.settings.upload_since})` : ""}.
      </p>
      <p>
        <button type="button" onclick={() => void download()} disabled={running !== null || !status.settings.has_password || dirty}>
          {running === "download" ? "Downloading…" : "Download eQSLs now"}
        </button>
        <button type="button" onclick={() => void upload()} disabled={running !== null || !status.settings.has_password || !status.settings.upload_since || dirty}
          title={status.settings.upload_since ? "" : "Set the date to upload from first"}>
          {running === "upload" ? "Uploading…" : "Upload now"}
        </button>
        <button type="button" class="link" onclick={() => void download(true)} disabled={running !== null || !status.settings.has_password || dirty}
          title="Ask eQSL for the whole inbox again, not just new eQSLs: for checking the whole log">Download everything again</button>
      </p>
      {#if runMessage}<p class="muted" aria-live="polite">{runMessage}</p>{/if}
      {#if status.last_download}
        <p class="muted small">
          Last download {when(status.last_download.at)}: {status.last_download.confirmed} new,
          {status.last_download.records} checked.{status.received_since ? ` Next asks for eQSLs since ${status.received_since} UTC.` : ""}
        </p>
      {/if}
      {#if status.last_upload}
        <p class="muted small">Last upload {when(status.last_upload.at)}: {status.last_upload.message}.</p>
        {#if status.last_upload.warnings.length > 0}
          <details>
            <summary>What eQSL said</summary>
            <ul class="mono small">{#each status.last_upload.warnings as w, i (i)}<li>{w}</li>{/each}</ul>
          </details>
        {/if}
      {/if}
      {#if status.last_error}<p class="banner error">Last run stopped: {status.last_error}</p>{/if}
      {#if status.failed.length > 0}
        <details>
          <summary>QSOs eQSL refused ({status.failed.length})</summary>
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
          <summary>eQSLs that match nothing in the log ({status.last_download.not_in_log})</summary>
          <p class="muted small">Usually a time, band or callsign logged differently at one end. Fix the QSO and download everything again.</p>
          <ul class="mono small">{#each status.last_download.unmatched as u, i (i)}<li>{u}</li>{/each}</ul>
        </details>
      {/if}
    </div>
  {/if}
  <p class="muted note">
    The password is stored encrypted, with a key kept only on this computer, and is never shown again.
    <button type="button" class="link help-link" onclick={() => app.openHelp("16-awards-and-lotw", "eqsl")}>More about eQSL</button>
  </p>
</section>
