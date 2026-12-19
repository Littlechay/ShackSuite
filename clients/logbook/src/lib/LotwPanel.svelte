<!--
  Settings: ARRL Logbook of the World. Confirmations are downloaded with the LoTW website
  login; uploads are signed by TQSL with a callsign certificate and Station Location set up in
  it. Both can run by themselves in the background.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import { ApiError, type LotwStatus, type LotwTestResult } from "@shacksuite/ui";
  import { app } from "./state.svelte";
  import { AutoSave } from "./autosave.svelte";
  import SaveState from "./SaveState.svelte";

  let status = $state<LotwStatus | null>(null);

  // The form. Passwords are never sent back, so their fields start empty: empty keeps them.
  let username = $state("");
  let password = $state("");
  let certPassword = $state("");
  let tqslPath = $state("");
  let location = $state("");
  let uploadCall = $state("");
  let uploadSince = $state("");
  let autoUpload = $state(false);
  let autoDownload = $state(false);
  let dirty = $state(false);

  let problems = $state<string[]>([]);
  let saved = $state(false);
  let busy = $state(false);
  let test = $state<LotwTestResult | null>(null);
  let testing = $state(false);
  let running = $state<"download" | "upload" | null>(null);
  let runMessage = $state<string | null>(null);

  function fill(s: LotwStatus) {
    status = s;
    const c = s.settings;
    username = c.username;
    password = certPassword = "";
    tqslPath = c.tqsl_path;
    location = c.station_location;
    uploadCall = c.upload_callsign;
    uploadSince = c.upload_since ?? "";
    autoUpload = c.auto_upload;
    autoDownload = c.auto_download;
    dirty = false;
  }

  async function load() {
    const api = app.api;
    try {
      const s = await api.getLotwStatus();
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

  async function save(event?: SubmitEvent, forget?: "password" | "certificate"): Promise<boolean> {
    event?.preventDefault();
    // Edits made while this save runs are saved by the next one; the form is left alone.
    const at = auto.edits;
    busy = true;
    try {
      await app.api.putLotwSettings({
        username: username.trim(),
        password: forget === "password" ? "" : password || undefined,
        certificate_password: forget === "certificate" ? "" : certPassword || undefined,
        tqsl_path: tqslPath.trim(),
        station_location: location.trim(),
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
      test = await app.api.testLotw();
    } catch (e) {
      problems = [e instanceof Error ? e.message : String(e)];
    } finally {
      testing = false;
    }
  }

  async function download(full = false) {
    running = "download";
    runMessage = null;
    try {
      const r = await app.api.downloadLotw(full);
      runMessage =
        r.confirmed > 0
          ? `${r.confirmed} new confirmation${r.confirmed === 1 ? "" : "s"}${r.details_added ? `; details added to ${r.details_added} QSOs` : ""}.`
          : `No new confirmations (${r.records} record${r.records === 1 ? "" : "s"} checked).`;
      if (r.not_in_log > 0) runMessage += ` ${r.not_in_log} LoTW confirmation${r.not_in_log === 1 ? " matches" : "s match"} nothing in the log.`;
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
      const r = await app.api.uploadLotw();
      runMessage = r.qsos === 0 ? "Nothing was waiting." : `${r.qsos} QSO${r.qsos === 1 ? "" : "s"} given to TQSL: ${r.message}.`;
      app.bumpLog();
    } catch (e) {
      runMessage = e instanceof Error ? e.message : String(e);
    } finally {
      running = null;
      await load();
    }
  }

  const when = (iso: string | null | undefined) => (iso ? `${iso.slice(0, 10)} ${iso.slice(11, 16)} UTC` : "");
  const stationCall = $derived(app.station?.callsign ?? "");
</script>

<section class="panel" id="lotw-settings">
  <div class="panel-head"><h2>Logbook of the World (LoTW)</h2></div>
  <form class="entry" onsubmit={auto.onsubmit} onchange={auto.onchange}>
    <fieldset>
      <legend>Download confirmations</legend>
      <label>
        LoTW username
        <input class="mono" bind:value={username} oninput={edited} autocomplete="username" spellcheck="false" placeholder="Usually your callsign" />
      </label>
      <label>
        LoTW password
        <input type="password" bind:value={password} oninput={edited} autocomplete="current-password"
          placeholder={status?.settings.has_password ? "Stored; type to change" : "The LoTW website password"} />
      </label>
      <label class="check wide">
        <input type="checkbox" bind:checked={autoDownload} onchange={edited} />
        Download new confirmations every few hours
      </label>
      <p class="muted note wide">
        This is the password for the LoTW website, not your certificate's. Downloading needs no TQSL and no
        certificate. Each confirmation is matched to the QSO in your log (same callsign, band and mode, within 30
        minutes), marked confirmed, and given the grid, state, zones and IOTA LoTW knows when the log has none.
        Nothing is added to the log.
        {#if status?.settings.has_password}
          <button type="button" class="link" onclick={() => void save(undefined, "password")}>Forget the password</button>
        {/if}
      </p>
    </fieldset>

    <fieldset>
      <legend>Upload with TQSL</legend>
      <label class="wide">
        TQSL program
        <input class="mono" bind:value={tqslPath} oninput={edited} spellcheck="false"
          placeholder={status?.tqsl ? `Found: ${status.tqsl}` : "C:\\Program Files (x86)\\TrustedQSL\\tqsl.exe"} />
      </label>
      <label>
        TQSL Station Location
        <input bind:value={location} oninput={edited} spellcheck="false" placeholder="As named in TQSL, e.g. Home" />
      </label>
      <label>
        Upload QSOs made as
        <input class="mono" bind:value={uploadCall} oninput={edited} spellcheck="false" placeholder={stationCall || "Your callsign"} />
      </label>
      <label>
        Upload QSOs made on or after
        <input class="mono" bind:value={uploadSince} oninput={edited} placeholder="YYYY-MM-DD" />
      </label>
      <label>
        Certificate password
        <input type="password" bind:value={certPassword} oninput={edited} autocomplete="off"
          placeholder={status?.settings.has_certificate_password ? "Stored; type to change" : "Only if your certificate has one"} />
      </label>
      <label class="check wide">
        <input type="checkbox" bind:checked={autoUpload} onchange={edited} />
        Upload new QSOs to LoTW by themselves (a minute after logging, and every 15 minutes)
      </label>
      <p class="muted note wide">
        TQSL signs each upload with your callsign certificate and the Station Location you name here, which must
        already be set up in TQSL. Leave the program box empty to use TQSL where it is normally installed. Only QSOs
        made as {uploadCall || stationCall || "your callsign"} (or with no callsign recorded) are sent, from the date
        above. Switching upload on for the first time starts from today unless you choose an earlier date.
        {#if status?.settings.has_certificate_password}
          <button type="button" class="link" onclick={() => void save(undefined, "certificate")}>Forget the certificate password</button>
        {/if}
      </p>
    </fieldset>

    <div class="actions">
      <button type="button" onclick={runTest} disabled={testing || !app.connected}>
        {testing ? "Checking…" : "Check login and TQSL"}
      </button>
      <SaveState {auto} />
    </div>

    {#if test}
      <ul class="check-results">
        <li class:ok-text={test.login_ok} class:error-text={!test.login_ok}>{test.login_ok ? "✓" : "✕"} Login: {test.login_message}</li>
        <li class:ok-text={!!test.tqsl_version} class:error-text={!test.tqsl_version}>
          {test.tqsl_version ? "✓" : "✕"} {test.tqsl_message}{test.tqsl_version ? ` (${test.tqsl_version})` : ""}
        </li>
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
        {status.confirmed.toLocaleString("en-GB")} QSOs confirmed on LoTW;
        {status.awaiting_confirmation.toLocaleString("en-GB")} uploaded and waiting;
        {status.pending_upload.toLocaleString("en-GB")} to upload{status.settings.upload_since ? ` (from ${status.settings.upload_since})` : ""}.
      </p>
      <p>
        <button type="button" onclick={() => void download()} disabled={running !== null || !status.settings.has_password || dirty}>
          {running === "download" ? "Downloading…" : "Download confirmations now"}
        </button>
        <button type="button" onclick={() => void upload()} disabled={running !== null || !status.settings.station_location || dirty}>
          {running === "upload" ? "Uploading…" : "Upload now"}
        </button>
        <button type="button" class="link" onclick={() => void download(true)} disabled={running !== null || !status.settings.has_password || dirty}
          title="Ask LoTW for every confirmation again, not just new ones: for checking the whole log">Download everything again</button>
      </p>
      {#if runMessage}<p class="muted" aria-live="polite">{runMessage}</p>{/if}
      {#if status.last_download}
        <p class="muted small">
          Last download {when(status.last_download.at)}: {status.last_download.confirmed} new,
          {status.last_download.records} checked.{status.last_qsl ? ` Next asks for confirmations since ${status.last_qsl}.` : ""}
        </p>
      {/if}
      {#if status.last_upload}
        <p class="muted small">Last upload {when(status.last_upload.at)}: {status.last_upload.message}.</p>
        {#if status.last_upload.tqsl_output.length > 0 && status.last_error}
          <details>
            <summary>What TQSL said</summary>
            <pre class="mono small">{status.last_upload.tqsl_output.join("\n")}</pre>
          </details>
        {/if}
      {/if}
      {#if status.last_error}<p class="banner error">Last run stopped: {status.last_error}</p>{/if}
      {#if status.last_download && status.last_download.unmatched.length > 0}
        <details>
          <summary>Confirmations that match nothing in the log ({status.last_download.not_in_log})</summary>
          <p class="muted small">Usually a time, band or callsign logged differently. Fix the QSO and download everything again.</p>
          <ul class="mono small">{#each status.last_download.unmatched as u, i (i)}<li>{u}</li>{/each}</ul>
        </details>
      {/if}
    </div>
  {/if}
  <p class="muted note">
    Passwords are stored encrypted, with a key kept only on this computer, and are never shown again.
    <button type="button" class="link help-link" onclick={() => app.openHelp("16-awards-and-lotw", "logbook-of-the-world")}>More about LoTW</button>
  </p>
</section>
