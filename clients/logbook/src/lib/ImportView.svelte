<script lang="ts">
  import type { ImportMode, ImportReport } from "@shacksuite/ui";
  import { app } from "./state.svelte";

  const MODES: Array<{ id: ImportMode; title: string; help: string }> = [
    {
      id: "merge",
      title: "Update existing QSOs",
      help: "Adds new QSOs, and fills in details that existing ones lack: names, grids, QSL and LoTW confirmations. Never replaces anything you've entered.",
    },
    {
      id: "overwrite",
      title: "Overwrite with the imported data",
      help: "Adds new QSOs, and lets the imported values replace existing ones. A QSO's callsign, date, time and mode never change.",
    },
    {
      id: "skip",
      title: "Add new QSOs only",
      help: "Leaves QSOs that are already in the log exactly as they are.",
    },
  ];

  let file = $state<File | null>(null);
  let mode = $state<ImportMode>("merge");
  let tolerance = $state(5);
  let report = $state<ImportReport | null>(null);
  let reportMode = $state<ImportMode>("merge"); // the mode `report` was produced with
  let error = $state<string | null>(null);
  let busy = $state(false);
  let dragging = $state(false);
  let exportMessage = $state<string | null>(null);

  function choose(chosen: File | undefined) {
    if (!chosen) return;
    file = chosen;
    report = null;
    error = null;
  }

  function picked(event: Event & { currentTarget: HTMLInputElement }) {
    choose(event.currentTarget.files?.[0]);
    event.currentTarget.value = ""; // allow picking the same file again
  }

  function dropped(event: DragEvent) {
    event.preventDefault();
    dragging = false;
    choose(event.dataTransfer?.files[0]);
  }

  async function run(dryRun: boolean) {
    if (!file) return;
    busy = true;
    error = null;
    try {
      // Send the raw bytes so the server can work out the file's encoding itself.
      const used = mode;
      report = await app.api.importAdif(await file.arrayBuffer(), {
        mode: used,
        dryRun,
        timeToleranceMinutes: tolerance,
      });
      reportMode = used;
      if (!dryRun) app.bumpLog();
    } catch (e) {
      report = null;
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  async function exportLog() {
    exportMessage = null;
    error = null;
    try {
      const { text, filename } = await app.api.exportAdif();
      const url = URL.createObjectURL(new Blob([text], { type: "text/plain;charset=utf-8" }));
      const link = document.createElement("a");
      link.href = url;
      link.download = filename;
      document.body.append(link);
      link.click();
      link.remove();
      URL.revokeObjectURL(url);
      exportMessage = `Exported the log as ${filename}.`;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  const changed = $derived(report ? Object.entries(report.field_updates) : []);
  const preserved = $derived(report ? Object.entries(report.preserved_fields) : []);
</script>

<section class="panel">
  <div class="panel-head"><h2>Import ADIF</h2></div>

  <label
    class="drop"
    class:dragging
    ondragover={(e) => {
      e.preventDefault();
      dragging = true;
    }}
    ondragleave={() => (dragging = false)}
    ondrop={dropped}
  >
    <input type="file" accept=".adi,.adif,.txt" onchange={picked} disabled={busy || !app.connected} />
    <span class="drop-title">
      {file ? `${file.name} (${(file.size / 1024).toFixed(0)} KB). Choose another?` : "Choose an ADIF file, or drop it here"}
    </span>
    <span class="muted">
      From any logging program or online logbook (LoTW, QRZ, eQSL, Club Log). QSOs are matched by
      callsign, mode, band and start time.
    </span>
  </label>

  {#if file}
    <fieldset class="modes">
      <legend>
        If a QSO is already in the log
        <button class="link help-link" onclick={() => app.openHelp("08-import-export", "if-a-qso-is-already-in-the-log")}>Which to choose?</button>
      </legend>
      {#each MODES as m (m.id)}
        <label class="choice">
          <input type="radio" name="mode" value={m.id} bind:group={mode} />
          <span><strong>{m.title}</strong><span class="muted">&nbsp;— {m.help}</span></span>
        </label>
      {/each}
      <details>
        <summary>Matching</summary>
        <label class="inline">
          Start times up to
          <input type="number" min="0" max="60" bind:value={tolerance} class="mono narrow" />
          minutes apart count as the same QSO
        </label>
      </details>
    </fieldset>

    <div class="actions">
      <button onclick={() => run(true)} disabled={busy || !app.connected}>
        {busy ? "Working…" : "Preview changes"}
      </button>
      <button class="primary" onclick={() => run(false)} disabled={busy || !app.connected}>Import</button>
      <span class="muted">A preview reports what would happen without changing the log.</span>
    </div>
  {/if}

  {#if error}
    <p class="banner error" role="alert">{error}</p>
  {/if}

  {#if report}
    <div class="report" aria-live="polite">
      {#if report.dry_run}
        <p class="banner warn"><strong>Preview only.</strong> Nothing has been changed yet.</p>
      {/if}
      <h3>{file?.name}</h3>
      <ul class="counts">
        <li><strong>{report.imported}</strong> {report.dry_run ? "would be added" : "added"}</li>
        {#if reportMode !== "skip"}
          <li><strong>{report.updated}</strong> {report.dry_run ? "would be updated" : "updated"}</li>
          <li><strong>{report.unchanged}</strong> already up to date</li>
        {:else}
          <li><strong>{report.skipped_duplicates}</strong> already in the log</li>
        {/if}
        <li class:bad={report.invalid > 0}><strong>{report.invalid}</strong> unusable</li>
        <li class="muted"><strong>{report.total_records}</strong> records in the file</li>
      </ul>

      {#if report.dry_run && !busy}
        <div class="actions">
          <button class="primary" onclick={() => run(false)}>Import now</button>
        </div>
      {/if}

      {#if report.incomplete_final_record}
        <p class="banner warn">The file ended part-way through a record; that last record was not imported.</p>
      {/if}

      {#if changed.length > 0}
        <h4>Details {report.dry_run ? "that would be" : ""} filled in or changed</h4>
        <p class="muted">Each field is shown with the number of QSOs affected.</p>
        <ul class="chips">
          {#each changed as [field, count] (field)}
            <li><code>{field}</code> × {count}</li>
          {/each}
        </ul>
      {/if}

      {#if preserved.length > 0}
        <details>
          <summary>{preserved.length} other fields kept as written</summary>
          <p class="muted">
            Nothing is lost. These fields aren't used by the Logbook yet, so they're stored exactly
            as they were in the file and written back when you export. Each is shown with the
            number of records that had it.
          </p>
          <ul class="chips">
            {#each preserved as [field, count] (field)}
              <li><code>{field}</code> × {count}</li>
            {/each}
          </ul>
        </details>
      {/if}

      {#if report.messages.length > 0}
        <details>
          <summary>{report.messages.length}{report.messages_truncated ? "+" : ""} messages</summary>
          <ul class="messages-list">
            {#each report.messages as message, i (i)}
              <li>{message}</li>
            {/each}
          </ul>
          {#if report.messages_truncated}
            <p class="muted">Only the first messages are shown.</p>
          {/if}
        </details>
      {/if}
    </div>
  {/if}
</section>

<section class="panel">
  <div class="panel-head"><h2>Export ADIF</h2></div>
  <p class="muted">Downloads the whole log as an ADIF file you can import into other programs.</p>
  <div class="actions">
    <button class="primary" onclick={exportLog} disabled={!app.connected}>Export the log</button>
    {#if exportMessage}<span class="ok-text">{exportMessage}</span>{/if}
  </div>
</section>
