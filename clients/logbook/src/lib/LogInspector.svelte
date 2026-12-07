<!--
  The QSO picked in the log, beside the list: who it was with, its confirmations (editable),
  the details awards count, and the actions. Every field the QSO holds is under "All fields".
-->
<script lang="ts">
  import {
    ApiError,
    compareWithLookup,
    lookupChanges,
    qslConfirmedBy,
    QSL_SERVICE_LABEL,
    type LookupComparison,
    type LookupField,
    type Qso,
  } from "@shacksuite/ui";
  import QslPanel from "./QslPanel.svelte";
  import { app } from "./state.svelte";

  let {
    qso,
    onchange,
    ondeleted,
    onclose,
    busy = false,
  }: {
    qso: Qso;
    onchange: (changes: Record<string, string | null>, what: string) => void;
    ondeleted: () => void;
    onclose: () => void;
    busy?: boolean;
  } = $props();

  let confirming = $state(false);
  let actionError = $state<string | null>(null);
  let allFields = $state(false);

  // A different QSO starts afresh.
  let lastId = -1;
  $effect(() => {
    if (qso.id !== lastId) {
      lastId = qso.id;
      confirming = false;
      actionError = null;
      lookup = null;
    }
  });

  const extra = $derived((qso.extra_fields ?? {}) as Record<string, string>);
  const confirmed = $derived(qslConfirmedBy(qso));

  /** The details awards count, where the QSO has them. */
  const facts = $derived(
    (
      [
        ["Country", qso.country],
        ["DXCC", qso.dxcc != null ? String(qso.dxcc) : null],
        ["Continent", qso.continent],
        ["CQ zone", extra.CQZ],
        ["ITU zone", extra.ITUZ],
        ["Grid", qso.grid],
        ["State", qso.state],
        ["County", qso.county],
        ["IOTA", qso.iota],
        ["POTA", qso.pota_ref],
        ["SOTA", qso.sota_ref],
        ["Name", qso.name],
        ["QTH", qso.qth],
        ["Power", qso.tx_power != null ? `${qso.tx_power} W` : null],
        ["Comment", qso.comment],
        ["Notes", qso.notes],
        ["My call", qso.station_callsign],
        ["My grid", qso.my_gridsquare],
        ["Source", qso.source],
      ] as [string, string | null | undefined][]
    ).filter(([, v]) => v != null && v !== ""),
  );

  function rawFields(q: Qso): Array<[string, string]> {
    const rows: Array<[string, string]> = [];
    for (const [key, value] of Object.entries(q)) {
      if (value === null || value === undefined || value === "") continue;
      if (key === "extra_fields" && typeof value === "object") {
        for (const [name, text] of Object.entries(value as Record<string, string>)) rows.push([name, String(text)]);
      } else {
        rows.push([key, String(value)]);
      }
    }
    return rows;
  }

  async function remove() {
    actionError = null;
    try {
      await app.api.deleteQso(qso.id);
      confirming = false;
      app.bumpLog();
      ondeleted();
    } catch (e) {
      actionError = e instanceof Error ? e.message : String(e);
    }
  }

  // Looking the QSO up on QRZ.com, to fill in what it lacks and choose where they differ.
  type Lookup =
    | { state: "looking" }
    | { state: "review" | "saving"; comparison: LookupComparison; useQrz: Set<LookupField>; stale: boolean }
    | { state: "done"; message: string; error?: boolean; settings?: boolean };
  let lookup = $state<Lookup | null>(null);

  const word = (label: string) => (/^[A-Z]{2,}/.test(label) ? label : label.toLowerCase());
  const listed = (names: string[]) =>
    names.length <= 1 ? (names[0] ?? "") : `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`;

  async function lookUp() {
    const q = qso;
    lookup = { state: "looking" };
    try {
      const info = await app.api.lookupCallsign(q.callsign ?? "");
      if (qso.id !== q.id) return;
      const comparison = compareWithLookup(q, info);
      const older = info.stale ? " (from an older saved answer: QRZ.com couldn't be reached)" : "";
      if (comparison.fills.length === 0 && comparison.conflicts.length === 0) {
        lookup = { state: "done", message: `This QSO already agrees with QRZ.com${older}.` };
      } else if (comparison.conflicts.length === 0) {
        await save(comparison, new Set(), info.stale === true);
      } else {
        lookup = { state: "review", comparison, useQrz: new Set(), stale: info.stale === true };
      }
    } catch (e) {
      if (qso.id !== q.id) return;
      const status = e instanceof ApiError ? e.status : 0;
      lookup =
        status === 404
          ? { state: "done", message: `QRZ.com has no record of ${q.callsign}.` }
          : status === 409
            ? { state: "done", message: "QRZ.com lookups aren't set up.", settings: true }
            : { state: "done", message: e instanceof Error ? e.message : String(e), error: true };
    }
  }

  function choose(field: LookupField, fromQrz: boolean) {
    if (lookup?.state !== "review") return;
    const next = new Set(lookup.useQrz);
    if (fromQrz) next.add(field);
    else next.delete(field);
    lookup = { ...lookup, useQrz: next };
  }

  async function save(comparison: LookupComparison, useQrz: Set<LookupField>, stale: boolean) {
    const q = qso;
    const changes = lookupChanges(comparison, useQrz);
    const names = [
      ...comparison.fills.map((d) => d.label),
      ...comparison.conflicts.filter((d) => useQrz.has(d.field)).map((d) => d.label),
    ];
    if (names.length === 0) {
      lookup = { state: "done", message: "Nothing changed: the log's details were kept." };
      return;
    }
    lookup = { state: "saving", comparison, useQrz, stale };
    try {
      await app.api.updateQso(q.id, changes);
      lookup = {
        state: "done",
        message: `Updated ${listed(names.map(word))} from QRZ.com${stale ? " (an older saved answer: QRZ.com couldn't be reached)" : ""}.`,
      };
      app.bumpLog();
    } catch (e) {
      lookup = { state: "done", message: e instanceof Error ? e.message : String(e), error: true };
    }
  }
</script>

<aside class="inspector" aria-label="The QSO with {qso.callsign}">
  <div class="inspector-head">
    <div>
      <div class="inspector-call mono">{qso.callsign}</div>
      <div class="muted small">
        {qso.qso_date} {qso.time_on?.slice(0, 5)}Z · {qso.band ?? ""}{qso.freq ? ` ${qso.freq} MHz` : ""} · {qso.submode ?? qso.mode}
        {#if qso.rst_sent || qso.rst_rcvd}· {qso.rst_sent ?? "–"}/{qso.rst_rcvd ?? "–"}{/if}
      </div>
    </div>
    <button class="dismiss" onclick={onclose} aria-label="Close the QSO" title="Close (Esc)">×</button>
  </div>

  <div class="inspector-confirmed" class:none={confirmed.length === 0}>
    {#if confirmed.length > 0}
      ✓ Confirmed by {confirmed.map((s) => QSL_SERVICE_LABEL[s]).join(", ")}
    {:else}
      Not confirmed yet
    {/if}
  </div>

  <h3 class="inspector-title">Confirmations</h3>
  <QslPanel {qso} {onchange} {busy} />

  {#if facts.length > 0}
    <h3 class="inspector-title">Details</h3>
    <dl class="facts">
      {#each facts as [label, value] (label)}
        <div><dt>{label}</dt><dd>{value}</dd></div>
      {/each}
    </dl>
  {/if}

  <div class="row-actions">
    <button onclick={() => app.editQso(qso)}>Edit</button>
    <button
      onclick={() => void lookUp()}
      disabled={lookup?.state === "looking" || lookup?.state === "saving"}
      title="Fill in details this QSO lacks from QRZ.com, and choose where they disagree"
    >
      {lookup?.state === "looking" ? "Looking up…" : "Look up on QRZ"}
    </button>
    {#if confirming}
      <span>Delete this QSO?</span>
      <button class="danger" onclick={() => void remove()}>Yes, delete</button>
      <button onclick={() => (confirming = false)}>Keep it</button>
    {:else}
      <button onclick={() => (confirming = true)}>Delete</button>
    {/if}
    {#if actionError}<span class="error-text">{actionError}</span>{/if}
  </div>

  {#if lookup && (lookup.state === "review" || lookup.state === "saving")}
    {@const l = lookup}
    <div class="lookup-review">
      <p>
        <strong>QRZ.com disagrees with the log.</strong> Choose which to keep for each. QRZ.com shows the
        station's details today, which may not be where it was when you worked it.{#if l.stale} This is an
          older saved answer: QRZ.com couldn't be reached.{/if}
      </p>
      <table class="choices">
        <thead><tr><th></th><th>In the log</th><th>On QRZ.com</th></tr></thead>
        <tbody>
          {#each l.comparison.conflicts as d (d.field)}
            <tr>
              <th scope="row">{d.label}</th>
              <td>
                <label class="pick">
                  <input type="radio" name="pick-{qso.id}-{d.field}" checked={!l.useQrz.has(d.field)}
                    onchange={() => choose(d.field, false)} disabled={l.state === "saving"} />
                  <span class:mono={d.field === "grid"}>{d.log}</span>
                </label>
              </td>
              <td>
                <label class="pick">
                  <input type="radio" name="pick-{qso.id}-{d.field}" checked={l.useQrz.has(d.field)}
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
        <button class="primary" disabled={l.state === "saving"} onclick={() => void save(l.comparison, l.useQrz, l.stale)}>
          {l.state === "saving" ? "Saving…" : "Save"}
        </button>
        <button onclick={() => (lookup = null)} disabled={l.state === "saving"}>Cancel</button>
      </div>
    </div>
  {:else if lookup?.state === "done"}
    <p class="lookup-result" class:error-text={lookup.error} aria-live="polite">
      {lookup.message}
      {#if lookup.settings}
        Enter your QRZ.com login in
        <button class="link" onclick={() => (app.tab = "settings")}>Settings</button>.
      {/if}
    </p>
  {/if}

  <details class="all-fields" bind:open={allFields}>
    <summary>All fields</summary>
    {#if allFields}
      <dl class="facts mono">
        {#each rawFields(qso) as [key, value] (key)}
          <div><dt>{key}</dt><dd>{value}</dd></div>
        {/each}
      </dl>
    {/if}
  </details>
</aside>
