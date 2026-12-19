<script lang="ts">
  import { untrack } from "svelte";
  import {
    ApiError,
    type QrzSettings,
    type QrzSyncStatus,
    type QrzTestResult,
  } from "@shacksuite/ui";
  import { app } from "./state.svelte";
  import { AutoSave } from "./autosave.svelte";
  import SaveState from "./SaveState.svelte";

  let stored = $state<QrzSettings | null>(null);
  let sync = $state<QrzSyncStatus | null>(null);

  // The form. Secrets are never sent back by the server, so their fields start empty; empty
  // means "keep what is stored".
  let username = $state("");
  let password = $state("");
  let apiKey = $state("");
  let lookupsEnabled = $state(true);
  let syncEnabled = $state(false);
  let uploadSince = $state("");
  let dirty = $state(false);

  let problems = $state<string[]>([]);
  let saved = $state(false);
  let busy = $state(false);
  let test = $state<QrzTestResult | null>(null);
  let testing = $state(false);
  let syncing = $state(false);
  let syncMessage = $state<string | null>(null);

  function fill(s: QrzSettings) {
    stored = s;
    username = s.username;
    password = apiKey = "";
    lookupsEnabled = s.lookups_enabled;
    syncEnabled = s.sync_enabled;
    uploadSince = s.upload_since ?? "";
    dirty = false;
  }

  async function load() {
    const api = app.api;
    try {
      const [s, st] = await Promise.all([api.getQrzSettings(), api.getQrzSync()]);
      if (api !== app.api) return;
      if (!dirty) fill(s);
      sync = st;
    } catch (e) {
      problems = [e instanceof Error ? e.message : String(e)];
    }
  }

  $effect(() => {
    void app.serverUrl;
    if (app.connected) untrack(() => void load());
  });

  // While upload is on, keep its status fresh (it runs in the background on the server).
  $effect(() => {
    if (!app.connected || !stored?.sync_enabled) return;
    const id = setInterval(async () => {
      try {
        sync = await app.api.getQrzSync();
      } catch {
        // The connection banner covers this.
      }
    }, 15_000);
    return () => clearInterval(id);
  });

  function edited() {
    dirty = true;
    saved = false;
    auto.edited();
  }

  async function save(event?: SubmitEvent, forget?: "password" | "api_key"): Promise<boolean> {
    event?.preventDefault();
    // Edits made while this save runs are saved by the next one; the form is left alone.
    const at = auto.edits;
    busy = true;
    try {
      const s = await app.api.putQrzSettings({
        username: username.trim(),
        // Left out keeps the stored secret; an empty string removes it.
        password: forget === "password" ? "" : password || undefined,
        api_key: forget === "api_key" ? "" : apiKey.trim() || undefined,
        lookups_enabled: lookupsEnabled,
        sync_enabled: syncEnabled,
        upload_since: uploadSince.trim() || undefined,
      });
      if (auto.edits === at) fill(s);
      else stored = s;
      sync = await app.api.getQrzSync();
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
      test = await app.api.testQrz();
    } catch (e) {
      problems = [e instanceof Error ? e.message : String(e)];
    } finally {
      testing = false;
    }
  }

  async function uploadNow() {
    syncing = true;
    syncMessage = null;
    try {
      const r = await app.api.runQrzSync();
      sync = r.status;
      const parts = [
        r.uploaded && `${r.uploaded} uploaded`,
        r.replaced && `${r.replaced} replaced`,
        r.already_there && `${r.already_there} already on QRZ`,
        r.refused && `${r.refused} refused`,
      ].filter(Boolean);
      syncMessage = parts.length ? parts.join(", ") + "." : "Nothing was waiting.";
    } catch (e) {
      syncMessage = e instanceof Error ? e.message : String(e);
    } finally {
      syncing = false;
    }
  }

  async function retry() {
    try {
      sync = await app.api.retryQrzSync();
    } catch (e) {
      syncMessage = e instanceof Error ? e.message : String(e);
    }
  }

  const when = (iso: string | null | undefined) => (iso ? `${iso.slice(0, 10)} ${iso.slice(11, 16)} UTC` : "");
</script>

<section class="panel">
  <div class="panel-head"><h2>QRZ.com</h2></div>
  <form class="entry" onsubmit={auto.onsubmit} onchange={auto.onchange}>
    <fieldset>
      <legend>Callsign lookups</legend>
      <label>
        Username
        <input class="mono" bind:value={username} oninput={edited} autocomplete="username" spellcheck="false" placeholder="Usually your callsign" />
      </label>
      <label>
        Password
        <input
          type="password"
          bind:value={password}
          oninput={edited}
          autocomplete="current-password"
          placeholder={stored?.has_password ? "Stored; type to change" : ""}
        />
      </label>
      <label class="check wide">
        <input type="checkbox" bind:checked={lookupsEnabled} onchange={edited} />
        Look callsigns up on QRZ as I type them in New QSO
      </label>
      {#if stored?.has_password}
        <p class="muted note wide">
          A password is stored.
          <button type="button" class="link" onclick={() => void save(undefined, "password")}>Forget it</button>
        </p>
      {/if}
    </fieldset>

    <fieldset>
      <legend>Logbook upload</legend>
      <label class="wide">
        Logbook API key
        <input
          class="mono"
          type="password"
          bind:value={apiKey}
          oninput={edited}
          autocomplete="off"
          spellcheck="false"
          placeholder={stored?.has_api_key ? "Stored; type to change" : "XXXX-XXXX-XXXX-XXXX"}
        />
      </label>
      <label>
        Upload QSOs made on or after
        <input class="mono" bind:value={uploadSince} oninput={edited} placeholder="YYYY-MM-DD" />
      </label>
      <label class="check wide">
        <input type="checkbox" bind:checked={syncEnabled} onchange={edited} />
        Upload QSOs to my QRZ logbook
      </label>
      <p class="muted note wide">
        The key is on your logbook's Settings page on QRZ.com. Upload runs every few minutes and
        soon after each QSO, sending new QSOs and replacing ones you have changed. Switching it on
        for the first time starts from today unless you choose an earlier date.
        {#if stored?.has_api_key}
          A key is stored.
          <button type="button" class="link" onclick={() => void save(undefined, "api_key")}>Forget it</button>
        {/if}
      </p>
    </fieldset>

    <div class="actions">
      <button type="button" onclick={runTest} disabled={testing || !app.connected}>
        {testing ? "Testing…" : "Test"}
      </button>
      <SaveState {auto} />
    </div>
    <p class="muted note">
      The password and key are stored encrypted, with a key kept only on this computer, and are
      never shown again.
      <button type="button" class="link help-link" onclick={() => app.openHelp("10-qrz")}>More about QRZ.com</button>
    </p>

    {#if test}
      <ul class="check-results">
        <li class:ok-text={test.lookups.ok} class:error-text={!test.lookups.ok}>
          {test.lookups.ok ? "✓" : "✕"} Lookups: {test.lookups.message}
        </li>
        <li class:ok-text={test.logbook.ok} class:error-text={!test.logbook.ok}>
          {test.logbook.ok ? "✓" : "✕"} Logbook: {test.logbook.message}
        </li>
      </ul>
    {/if}

    {#if problems.length > 0}
      <div class="banner error" role="alert">
        <ul>
          {#each problems as problem (problem)}<li>{problem}</li>{/each}
        </ul>
      </div>
    {/if}
  </form>

  {#if stored?.sync_enabled && sync}
    <div class="sync-status">
      <h3>Upload</h3>
      <p>
        {sync.pending} QSO{sync.pending === 1 ? "" : "s"} waiting.
        {#if sync.last_sync_at}
          Last run {when(sync.last_sync_at)}{sync.last_sync_status ? `: ${sync.last_sync_status}` : ""}.
        {/if}
        <button type="button" onclick={uploadNow} disabled={syncing || !app.connected}>
          {syncing ? "Uploading…" : "Upload now"}
        </button>
        {#if syncMessage}<span class="muted">{syncMessage}</span>{/if}
      </p>
      {#if sync.last_error}
        <p class="banner error">Upload stopped: {sync.last_error}</p>
      {/if}
      {#if sync.failed.length > 0}
        <details>
          <summary>{sync.failed.length} QSO{sync.failed.length === 1 ? "" : "s"} refused by QRZ</summary>
          <p class="muted note">
            These are tried again when you change them, or now with
            <button type="button" class="link" onclick={retry}>Retry</button>.
          </p>
          <ul class="messages-list">
            {#each sync.failed as f (f.qso_id)}
              <li><span class="mono">{f.callsign}</span> {f.qso_date} {f.time_on.slice(0, 5)}: {f.error}</li>
            {/each}
          </ul>
        </details>
      {/if}
    </div>
  {/if}
</section>
