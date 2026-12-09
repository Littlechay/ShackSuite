<!--
  The Log: a workspace for looking after the log. Views down the left (today's run, what's
  waiting for LoTW, cards to send...), one compact filter bar, totals for what is shown, the
  whole log in one scrolling list with each QSO's confirmations at a glance, the QSO picked
  open beside it, and changes to many QSOs at once, each of which can be undone.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import {
    QSL_SERVICES,
    QSL_SERVICE_LABEL,
    QSL_SERVICE_LETTER,
    parseLogSearch,
    qslBadges,
    qslChange,
    rowTint,
    utcDate,
    type LogSummary,
    type Qso,
    type QsoChange,
    type QsoFilter,
    type QslCondition,
    type QslService,
    type QsoSort,
    bandChoices,
  } from "@shacksuite/ui";
  import { app } from "./state.svelte";
  import { DATE_LABEL, logFilter, toQsoFilter, type DateRange, type LogViewDef } from "./logFilter.svelte";
  import { confirmSources } from "./confirmSources.svelte";
  import DropMenu from "./DropMenu.svelte";
  import LogInspector from "./LogInspector.svelte";

  const ALL_BAND_CHOICES = ["160m", "80m", "60m", "40m", "30m", "20m", "17m", "15m", "12m", "10m", "6m", "4m", "2m", "70cm", "23cm"];
  /** The station's bands, and any band already in the filter. */
  const BANDS = $derived(bandChoices(app.bands, ALL_BAND_CHOICES, ...logFilter.s.bands));
  const MODES = ["SSB", "CW", "FT8", "FT4", "RTTY", "PSK31", "JS8", "AM", "FM", "DIGITALVOICE"];

  /** Rows are all one height, so the list can hold the whole log and draw only what shows. The
   *  height is measured once drawn, as fonts differ from one computer to another. */
  let ROW = $state(30);
  const PAGE = 200;

  // ---------------------------------------------------------------------------------------
  // Columns, chosen on this computer.

  type Column = { id: string; label: string; sort?: QsoSort; cls?: string };
  const COLUMNS: Column[] = [
    { id: "date", label: "Date (UTC)", sort: "date", cls: "mono" },
    { id: "time", label: "Time", cls: "mono" },
    { id: "call", label: "Callsign", sort: "call", cls: "mono call" },
    { id: "band", label: "Band", sort: "band" },
    { id: "freq", label: "MHz", sort: "freq", cls: "mono num" },
    { id: "mode", label: "Mode", sort: "mode" },
    { id: "qsl", label: "QSL" },
    { id: "sent", label: "Sent", cls: "mono" },
    { id: "rcvd", label: "Rcvd", cls: "mono" },
    { id: "name", label: "Name", sort: "name" },
    { id: "qth", label: "QTH" },
    { id: "grid", label: "Grid", sort: "grid", cls: "mono" },
    { id: "country", label: "Country", sort: "country" },
    { id: "refs", label: "Refs" },
    { id: "comment", label: "Comment" },
  ];
  const COLS_KEY = "shacksuite.logColumns";
  const DEFAULT_HIDDEN = ["refs", "comment"];
  let hidden = $state<string[]>(
    (() => {
      try {
        const v = JSON.parse(localStorage.getItem(COLS_KEY) ?? "null") as unknown;
        return Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : DEFAULT_HIDDEN;
      } catch {
        return DEFAULT_HIDDEN;
      }
    })(),
  );
  $effect(() => {
    const json = JSON.stringify(hidden);
    try {
      localStorage.setItem(COLS_KEY, json);
    } catch {
      // Not saved.
    }
  });
  const columns = $derived(COLUMNS.filter((c) => !hidden.includes(c.id)));
  function toggleColumn(id: string) {
    hidden = hidden.includes(id) ? hidden.filter((h) => h !== id) : [...hidden, id];
  }

  function cell(q: Qso, id: string): string {
    switch (id) {
      case "date":
        return q.qso_date ?? "";
      case "time":
        return q.time_on?.slice(0, 5) ?? "";
      case "call":
        return q.callsign ?? "";
      case "band":
        return q.band ?? "";
      case "freq":
        return q.freq != null ? String(q.freq) : "";
      case "mode":
        return q.submode ?? q.mode ?? "";
      case "sent":
        return q.rst_sent ?? "";
      case "rcvd":
        return q.rst_rcvd ?? "";
      case "name":
        return q.name ?? "";
      case "qth":
        return q.qth ?? "";
      case "grid":
        return q.grid ?? "";
      case "country":
        return q.country ?? "";
      case "refs":
        return [q.iota, q.pota_ref, q.sota_ref].filter(Boolean).join(" ");
      case "comment":
        return q.comment ?? "";
      default:
        return "";
    }
  }

  // ---------------------------------------------------------------------------------------
  // The list: pages fetched as they scroll into view.

  const filter = $derived(logFilter.value);
  const filterKey = $derived(JSON.stringify(filter));

  let pages = $state<Record<number, Qso[]>>({});
  let total = $state<number | null>(null);
  let logTotal = $state(0);
  let error = $state<string | null>(null);
  let generation = 0;
  const loading = new Set<number>();

  let scroller: HTMLDivElement | undefined = $state();
  let scrollTop = $state(0);
  let viewHeight = $state(600);

  const first = $derived(Math.max(0, Math.floor(scrollTop / ROW) - 8));
  const last = $derived(Math.min(total ?? 0, Math.ceil((scrollTop + viewHeight) / ROW) + 8));

  function fetchPage(page: number, gen: number, wanted: QsoFilter) {
    if (loading.has(page)) return;
    loading.add(page);
    const api = app.api;
    api
      .listQsos(PAGE, page * PAGE, wanted)
      .then((r) => {
        if (gen !== generation) return;
        pages = { ...pages, [page]: r.items };
        total = r.total;
        logTotal = r.log_total ?? r.total;
        error = null;
      })
      .catch((e: unknown) => {
        if (gen === generation) error = e instanceof Error ? e.message : String(e);
      })
      .finally(() => loading.delete(page));
  }

  // A new filter starts again at the top; a change to the log reloads what is in view.
  let lastFilterKey = "";
  $effect(() => {
    const key = filterKey;
    void app.logVersion;
    void app.api;
    const wanted = filter;
    let wait: ReturnType<typeof setTimeout> | undefined;
    untrack(() => {
      generation += 1;
      const gen = generation;
      loading.clear();
      const newFilter = key !== lastFilterKey;
      lastFilterKey = key;
      if (newFilter) {
        pages = {};
        total = null;
        scroller?.scrollTo({ top: 0 });
        scrollTop = 0;
        focus = 0;
      }
      wait = setTimeout(
        () => {
          const from = Math.floor(first / PAGE);
          const to = Math.max(from, Math.floor(Math.max(first, last - 1) / PAGE));
          // Pages out of view are dropped, to be fetched afresh when they come back.
          if (!newFilter) {
            pages = Object.fromEntries(Object.entries(pages).filter(([p]) => +p >= from && +p <= to));
          }
          for (let p = from; p <= to; p++) fetchPage(p, gen, wanted);
        },
        newFilter ? 200 : 0,
      );
    });
    return () => clearTimeout(wait);
  });

  // Pages scrolled into view.
  $effect(() => {
    if (total === null) return;
    const from = Math.floor(first / PAGE);
    const to = Math.floor(Math.max(first, last - 1) / PAGE);
    const wanted = filter;
    untrack(() => {
      for (let p = from; p <= to; p++) if (!pages[p]) fetchPage(p, generation, wanted);
    });
  });

  // Measures the real row height whenever rows are drawn.
  $effect(() => {
    void visible.length;
    void pages;
    const rows = scroller?.querySelectorAll<HTMLTableRowElement>("tbody tr[data-row]") ?? [];
    if (rows.length < 3) return;
    const a = rows[1]!.getBoundingClientRect().top;
    const b = rows[rows.length - 1]!.getBoundingClientRect().top;
    const h = (b - a) / (rows.length - 2);
    if (h > 10 && Math.abs(h - ROW) > 0.05) ROW = h;
  });

  function at(i: number): Qso | undefined {
    return pages[Math.floor(i / PAGE)]?.[i % PAGE];
  }

  const visible = $derived(Array.from({ length: Math.max(0, last - first) }, (_, k) => first + k));

  // ---------------------------------------------------------------------------------------
  // Totals and view counts.

  let summary = $state<LogSummary | null>(null);
  $effect(() => {
    void filterKey;
    void app.logVersion;
    void confirmSources.list.join();
    const api = app.api;
    const wanted = filter;
    const wait = setTimeout(() => {
      api.summariseQsos(wanted).then(
        (s) => {
          if (api === app.api) summary = s;
        },
        () => {},
      );
    }, 300);
    return () => clearTimeout(wait);
  });

  let counts = $state<Record<string, number>>({});
  $effect(() => {
    void app.logVersion;
    void confirmSources.list.join();
    const views = logFilter.views;
    const api = app.api;
    if (!app.connected) return;
    const wait = setTimeout(() => {
      for (const v of views) {
        api.listQsos(1, 0, toQsoFilter(v.filter)).then(
          (r) => (counts = { ...counts, [v.id]: r.total }),
          () => {},
        );
      }
    }, 600);
    return () => clearTimeout(wait);
  });

  const days = $derived((summary?.by_day ?? []).slice(0, 14).reverse());
  const dayMax = $derived(Math.max(1, ...days.map((d) => d.count)));

  // ---------------------------------------------------------------------------------------
  // Picking and selecting.

  let focus = $state(0);
  let openId = $state<number | null>(null);
  let openQso = $state<Qso | null>(null);
  const selected = new SvelteSet<number>();
  let anchor = 0;

  // The open QSO follows the log as it changes.
  $effect(() => {
    const id = openId;
    void app.logVersion;
    if (id === null) {
      openQso = null;
      return;
    }
    const api = app.api;
    api.getQso(id).then(
      (q) => {
        if (openId === id) openQso = q;
      },
      () => {
        if (openId === id) openId = null;
      },
    );
  });

  function rowClick(i: number, q: Qso, e: MouseEvent) {
    focus = i;
    if (e.shiftKey) {
      const [a, b] = [Math.min(anchor, i), Math.max(anchor, i)];
      for (let k = a; k <= b; k++) {
        const r = at(k);
        if (r) selected.add(r.id);
      }
      return;
    }
    if (e.ctrlKey || e.metaKey) {
      toggleSelect(q.id);
      anchor = i;
      return;
    }
    anchor = i;
    openId = openId === q.id ? null : q.id;
  }

  function toggleSelect(id: number) {
    if (selected.has(id)) selected.delete(id);
    else selected.add(id);
  }

  function scrollToRow(i: number) {
    if (!scroller) return;
    const top = i * ROW;
    const head = 30;
    if (top < scroller.scrollTop) scroller.scrollTop = top;
    else if (top + ROW > scroller.scrollTop + viewHeight - head) scroller.scrollTop = top + ROW - viewHeight + head;
  }

  function keydown(e: KeyboardEvent) {
    if ((e.target as HTMLElement).closest("input, select, textarea")) return;
    const n = total ?? 0;
    const move = (to: number) => {
      e.preventDefault();
      focus = Math.max(0, Math.min(n - 1, to));
      scrollToRow(focus);
      if (openId !== null) {
        const q = at(focus);
        if (q) openId = q.id;
      }
    };
    switch (e.key) {
      case "ArrowDown":
        return move(focus + 1);
      case "ArrowUp":
        return move(focus - 1);
      case "PageDown":
        return move(focus + Math.floor(viewHeight / ROW) - 1);
      case "PageUp":
        return move(focus - Math.floor(viewHeight / ROW) + 1);
      case "Home":
        return move(0);
      case "End":
        return move(n - 1);
      case "Enter": {
        const q = at(focus);
        if (q) {
          e.preventDefault();
          openId = openId === q.id ? null : q.id;
        }
        return;
      }
      case " ": {
        const q = at(focus);
        if (q) {
          e.preventDefault();
          toggleSelect(q.id);
        }
        return;
      }
      case "Escape":
        if (openId !== null) openId = null;
        else selected.clear();
        return;
    }
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const quick: Record<string, () => void> = {
      s: () => void mark("card", "sent", "Y", "B"),
      d: () => void mark("card", "sent", "Y", "D"),
      q: () => void mark("card", "sent", "Q"),
      r: () => void mark("card", "rcvd", "Y"),
      l: () => void mark("lotw", "rcvd", "Y"),
    };
    const action = quick[e.key.toLowerCase()];
    if (action) {
      e.preventDefault();
      action();
    }
  }

  function globalKey(e: KeyboardEvent) {
    if (app.tab !== "log") return;
    if (e.key === "/" && !(e.target as HTMLElement).closest("input, select, textarea")) {
      e.preventDefault();
      searchBox?.focus();
    }
  }

  // ---------------------------------------------------------------------------------------
  // Changes, one QSO or many, with undo.

  let busy = $state(false);
  let undo = $state<{ label: string; items: QsoChange[] } | null>(null);
  let undoTimer: ReturnType<typeof setTimeout> | undefined;

  async function apply(items: QsoChange[], label: string) {
    if (items.length === 0) return;
    busy = true;
    try {
      const r = await app.api.batchUpdateQsos(items);
      clearTimeout(undoTimer);
      undo = { label: `${label}${r.updated > 1 ? ` (${r.updated} QSOs)` : ""}`, items: r.previous };
      undoTimer = setTimeout(() => (undo = null), 20000);
      app.bumpLog();
    } catch (e) {
      app.showNotice(`Couldn't change the QSOs: ${e instanceof Error ? e.message : String(e)}`, 10, true);
    } finally {
      busy = false;
    }
  }

  async function undoLast() {
    if (!undo) return;
    const items = undo.items;
    undo = null;
    busy = true;
    try {
      await app.api.batchUpdateQsos(items);
      app.bumpLog();
    } catch (e) {
      app.showNotice(`Couldn't undo: ${e instanceof Error ? e.message : String(e)}`, 10, true);
    } finally {
      busy = false;
    }
  }

  /** The QSOs an action applies to: the selection, or else the focused row. */
  function targets(): number[] {
    if (selected.size > 0) return [...selected];
    const q = at(focus);
    return q ? [q.id] : [];
  }

  async function mark(service: "card" | "lotw" | "eqsl", side: "sent" | "rcvd", letter: string | null, via?: string) {
    const ids = targets();
    const changes = qslChange(service, side, letter, utcDate(), via);
    const names = { card: "Card", lotw: "LoTW", eqsl: "eQSL" };
    const viaWord = via ? { B: " via the bureau", D: " direct", E: " electronically", M: " via the manager" }[via] ?? "" : "";
    const what =
      letter === null
        ? `${names[service]} ${side === "sent" ? "sent" : "received"} cleared`
        : `${names[service]} ${side === "sent" ? (letter === "Q" ? "queued" : "sent") : letter === "R" ? "requested" : "received"}${viaWord}`;
    await apply(ids.map((id) => ({ id, changes })), what);
  }

  let selectingAll = $state(false);
  async function selectAllMatching() {
    const n = total ?? 0;
    if (n === 0) return;
    selectingAll = true;
    try {
      const wanted = filter;
      for (let offset = 0; offset < n; offset += 1000) {
        const r = await app.api.listQsos(1000, offset, wanted);
        for (const q of r.items) selected.add(q.id);
      }
    } finally {
      selectingAll = false;
    }
  }

  // ---------------------------------------------------------------------------------------
  // The filter bar.

  let searchBox: HTMLInputElement | undefined = $state();
  const parsed = $derived(parseLogSearch(logFilter.s.search));

  function qslFor(s: QslService): QslCondition | undefined {
    return logFilter.s.qsl.find((c) => c.startsWith(`${s}:`));
  }
  function setQsl(s: QslService, c: QslCondition | null) {
    const rest = logFilter.s.qsl.filter((x) => !x.startsWith(`${s}:`));
    logFilter.s.qsl = c ? [...rest, c] : rest;
  }
  const QSL_CHOICES: { state: string; label: string; services: QslService[] }[] = [
    { state: "rcvd", label: "Confirmed", services: ["lotw", "card", "eqsl", "qrz", "clublog"] },
    { state: "not_rcvd", label: "Not confirmed", services: ["lotw", "card", "eqsl", "qrz", "clublog"] },
    { state: "sent", label: "Sent", services: ["lotw", "card", "eqsl", "qrz", "clublog"] },
    { state: "not_sent", label: "Not sent", services: ["lotw", "card", "eqsl", "qrz", "clublog"] },
    { state: "to_send", label: "To send", services: ["card"] },
    { state: "requested", label: "Asked for", services: ["card"] },
    { state: "not_asked", label: "Not asked", services: ["card"] },
  ];
  const qslSummary = $derived(
    logFilter.s.qsl
      .map((c) => {
        const [s, st] = c.split(":") as [QslService, string];
        const label = QSL_CHOICES.find((x) => x.state === st)?.label.toLowerCase() ?? st;
        return `${QSL_SERVICE_LABEL[s]} ${label}`;
      })
      .join(", "),
  );

  function setRange(r: DateRange) {
    logFilter.s.range = r;
  }

  let naming = $state(false);
  let viewName = $state("");
  function saveView() {
    logFilter.saveView(viewName);
    naming = false;
    viewName = "";
  }

  function pickView(v: LogViewDef) {
    logFilter.show(v);
    selected.clear();
  }

  function pickDay(date: string) {
    logFilter.s.range = "custom";
    logFilter.s.from = date;
    logFilter.s.to = date;
  }

  const confirmedPct = $derived(summary && summary.qsos > 0 ? Math.round((summary.confirmed / summary.qsos) * 100) : 0);
  const sources = $derived(confirmSources.list);
  const fmt = (n: number) => n.toLocaleString("en-GB");
</script>

<svelte:window onkeydown={globalKey} />

<section class="logws" class:inspecting={openQso !== null}>
  <!-- Views -->
  <nav class="log-views" aria-label="Log views">
    {#each logFilter.views as v (v.id)}
      <div class="log-view-row">
        <button
          class="log-view"
          class:active={logFilter.current?.id === v.id}
          title={v.hint}
          onclick={() => pickView(v)}
        >
          <span>{v.label}</span>
          <span class="count">{counts[v.id] !== undefined ? fmt(counts[v.id] ?? 0) : ""}</span>
        </button>
        {#if !v.builtIn}
          <button class="dismiss small" onclick={() => logFilter.removeView(v.id)} aria-label="Remove the view {v.label}" title="Remove this view">×</button>
        {/if}
      </div>
    {/each}
    {#if naming}
      <form class="name-view" onsubmit={(e) => (e.preventDefault(), saveView())}>
        <!-- svelte-ignore a11y_autofocus -->
        <input bind:value={viewName} placeholder="Name this view" aria-label="Name for the view" autofocus />
        <div class="row-actions">
          <button class="primary small" type="submit" disabled={!viewName.trim()}>Save</button>
          <button class="small" type="button" onclick={() => (naming = false)}>Cancel</button>
        </div>
      </form>
    {:else if logFilter.active && !logFilter.current}
      <button class="link save-view" onclick={() => (naming = true)}>+ Save these filters as a view</button>
    {/if}
  </nav>

  <div class="log-main">
    <!-- Filters -->
    <form class="logbar" onsubmit={(e) => e.preventDefault()} aria-label="Filter the log">
      <input
        class="log-search"
        type="search"
        bind:this={searchBox}
        bind:value={logFilter.s.search}
        placeholder="Callsign, name, QTH… or band:20m !lotw"
        title={"Type a callsign (VK*, */P), or words to find in names, QTHs, comments and references.\nTokens: band:20m,40m  mode:cw  country:japan  from:2026-01-01  to:…\nlotw:rcvd  card:to_send  eqsl:sent  !lotw (not confirmed on LoTW).  Press / to come here."}
        autocomplete="off"
        spellcheck="false"
      />

      <DropMenu title="Bands">
        {#snippet label()}<span class:set={logFilter.s.bands.length > 0}>{logFilter.s.bands.length ? logFilter.s.bands.join(", ") : "Band"}</span>{/snippet}
        <div class="chip-grid">
          {#each BANDS as b (b)}
            <button type="button" class="chip" class:on={logFilter.s.bands.includes(b)} aria-pressed={logFilter.s.bands.includes(b)} onclick={() => logFilter.toggle("bands", b)}>{b}</button>
          {/each}
        </div>
        {#if logFilter.s.bands.length}<button type="button" class="link" onclick={() => (logFilter.s.bands = [])}>Any band</button>{/if}
      </DropMenu>

      <DropMenu title="Modes">
        {#snippet label()}<span class:set={logFilter.s.modes.length > 0}>{logFilter.s.modes.length ? logFilter.s.modes.join(", ") : "Mode"}</span>{/snippet}
        <div class="chip-grid">
          {#each MODES as m (m)}
            <button type="button" class="chip" class:on={logFilter.s.modes.includes(m)} aria-pressed={logFilter.s.modes.includes(m)} onclick={() => logFilter.toggle("modes", m)}>{m}</button>
          {/each}
        </div>
        {#if logFilter.s.modes.length}<button type="button" class="link" onclick={() => (logFilter.s.modes = [])}>Any mode</button>{/if}
      </DropMenu>

      <DropMenu title="Dates (UTC)">
        {#snippet label()}<span class:set={logFilter.s.range !== ""}>{logFilter.s.range === "custom" ? `${logFilter.s.from || "…"} – ${logFilter.s.to || "…"}` : DATE_LABEL[logFilter.s.range]}</span>{/snippet}
        <div class="menu-list">
          {#each Object.entries(DATE_LABEL) as [r, l] (r)}
            <button type="button" class="menu-item" aria-pressed={logFilter.s.range === r} onclick={() => setRange(r as DateRange)}>{l}</button>
          {/each}
        </div>
        {#if logFilter.s.range === "custom"}
          <div class="date-pair">
            <label>From <input type="date" bind:value={logFilter.s.from} /></label>
            <label>To <input type="date" bind:value={logFilter.s.to} /></label>
          </div>
        {/if}
      </DropMenu>

      <DropMenu title="Confirmations">
        {#snippet label()}<span class:set={logFilter.s.qsl.length > 0 || logFilter.s.confirmed !== "" || logFilter.s.need !== ""}>
            {[qslSummary, logFilter.s.need === "entity" ? "new country" : logFilter.s.need === "band" ? "new band-country" : ""]
              .filter(Boolean)
              .join(", ") || (logFilter.s.confirmed === "yes" ? "Confirmed" : logFilter.s.confirmed === "no" ? "Unconfirmed" : "QSL")}
          </span>{/snippet}
        <div class="qsl-filter">
          <div class="qsl-filter-row">
            <span class="qsl-filter-name">Any source</span>
            <div class="segmented small">
              <button type="button" aria-pressed={logFilter.s.confirmed === ""} onclick={() => (logFilter.s.confirmed = "")}>Either</button>
              <button type="button" aria-pressed={logFilter.s.confirmed === "yes"} onclick={() => (logFilter.s.confirmed = "yes")}>Confirmed</button>
              <button type="button" aria-pressed={logFilter.s.confirmed === "no"} onclick={() => (logFilter.s.confirmed = "no")}>Not confirmed</button>
            </div>
          </div>
          <div class="qsl-filter-row">
            <span class="qsl-filter-name" title="Only QSOs that would give a confirmation you don't have yet">Would be new</span>
            <div class="segmented small">
              <button type="button" aria-pressed={logFilter.s.need === ""} onclick={() => (logFilter.s.need = "")}>Any</button>
              <button type="button" aria-pressed={logFilter.s.need === "entity"} onclick={() => (logFilter.s.need = "entity")}
                title="The country isn't confirmed yet">Country</button>
              <button type="button" aria-pressed={logFilter.s.need === "band"} onclick={() => (logFilter.s.need = "band")}
                title="The country isn't confirmed on this band yet">Country on the band</button>
            </div>
          </div>
          {#each QSL_SERVICES as s (s)}
            <div class="qsl-filter-row">
              <span class="qsl-filter-name">{QSL_SERVICE_LABEL[s]}</span>
              <div class="segmented small">
                <button type="button" aria-pressed={!qslFor(s)} onclick={() => setQsl(s, null)}>Any</button>
                {#each QSL_CHOICES.filter((c) => c.services.includes(s)) as c (c.state)}
                  <button type="button" aria-pressed={qslFor(s) === `${s}:${c.state}`} onclick={() => setQsl(s, `${s}:${c.state}` as QslCondition)}>{c.label}</button>
                {/each}
              </div>
            </div>
          {/each}
        </div>
      </DropMenu>

      <div class="counts-as" role="group" aria-label="What counts as confirmed">
        <span class="muted small" title="What counts as a confirmation, everywhere in the program: these colours, the Awards tab, and the colours of spots and decodes">Counts:</span>
        {#each QSL_SERVICES as s (s)}
          <button
            type="button"
            class="chip"
            class:on={confirmSources.has(s)}
            aria-pressed={confirmSources.has(s)}
            title="{QSL_SERVICE_LABEL[s]} confirmations {confirmSources.has(s) ? 'count' : "don't count"} (for the whole program)"
            onclick={() => void confirmSources.toggle(s)}>{QSL_SERVICE_LABEL[s]}</button
          >
        {/each}
      </div>

      <span class="grow"></span>
      {#if logFilter.active}<button type="button" class="small" onclick={() => logFilter.clear()}>Clear</button>{/if}
      <DropMenu title="Columns" align="right">
        {#snippet label()}Columns{/snippet}
        <div class="menu-list">
          {#each COLUMNS as c (c.id)}
            <label class="check"><input type="checkbox" checked={!hidden.includes(c.id)} onchange={() => toggleColumn(c.id)} /> {c.label}</label>
          {/each}
        </div>
      </DropMenu>
    </form>

    {#if parsed.unknown.length > 0}
      <p class="muted small search-note">Not understood: {parsed.unknown.join(" ")}. Hover over the search box for what it takes.</p>
    {/if}

    <!-- Totals for what's shown -->
    {#if summary && summary.qsos > 0}
      <div class="log-summary" aria-live="polite">
        <span><strong>{fmt(summary.qsos)}</strong> QSO{summary.qsos === 1 ? "" : "s"}</span>
        <span><strong>{fmt(summary.callsigns)}</strong> calls</span>
        <span><strong>{fmt(summary.countries)}</strong> countries</span>
        <span title="Confirmed by {sources.map((s) => QSL_SERVICE_LABEL[s]).join(', ') || 'nothing'}"><strong>{confirmedPct}%</strong> confirmed</span>
        {#if summary.days > 1}<span><strong>{fmt(summary.days)}</strong> days</span>{/if}
        <span class="band-mix">
          {#each summary.bands.slice(0, 8) as b (b.key)}
            <button class="chip" class:on={logFilter.s.bands.includes(b.key)} onclick={() => logFilter.toggle("bands", b.key)} title="Show only {b.key}">{b.key} <span class="count">{fmt(b.count)}</span></button>
          {/each}
        </span>
        {#if days.length > 1}
          <span class="day-bars" role="group" aria-label="QSOs per day">
            {#each days as d (d.key)}
              <button class="day-bar" style:height="{4 + (d.count / dayMax) * 22}px" title="{d.key}: {d.count} QSOs — show that day" aria-label="{d.key}, {d.count} QSOs" onclick={() => pickDay(d.key)}></button>
            {/each}
          </span>
        {/if}
      </div>
    {/if}

    {#if error && total === null}
      <p class="muted">Couldn't load the log: {error}</p>
    {:else if total === 0 && logTotal === 0 && !logFilter.active}
      <p class="empty">
        The log is empty. Add a contact under <strong>New QSO</strong>, or bring in an existing log under
        <strong>Import / Export</strong>.
      </p>
    {:else if total === 0}
      <p class="empty">
        No QSOs match. <button class="link" onclick={() => logFilter.clear()}>Show the whole log</button>
      </p>
    {:else}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div
        class="table-wrap log-scroll"
        bind:this={scroller}
        bind:clientHeight={viewHeight}
        onscroll={(e) => (scrollTop = e.currentTarget.scrollTop)}
        onkeydown={keydown}
        tabindex="0"
        role="grid"
        aria-label="The log"
        aria-rowcount={total ?? undefined}
        aria-multiselectable="true"
      >
        <table class="log ws">
          <thead>
            <tr>
              <th class="pick-col">
                <input
                  type="checkbox"
                  aria-label="Select every QSO shown"
                  checked={selected.size > 0 && selected.size >= (total ?? 0)}
                  indeterminate={selected.size > 0 && selected.size < (total ?? 0)}
                  onchange={() => (selected.size > 0 ? selected.clear() : void selectAllMatching())}
                />
              </th>
              {#each columns as c (c.id)}
                <th class:num={c.id === "freq"} aria-sort={c.sort && logFilter.s.sort === c.sort ? (logFilter.s.dir === "asc" ? "ascending" : "descending") : undefined}>
                  {#if c.sort}
                    <button class="sort" onclick={() => logFilter.sortBy(c.sort!)} title="Sort by {c.label.toLowerCase()}">
                      {c.label}{#if logFilter.s.sort === c.sort}<span aria-hidden="true">{logFilter.s.dir === "asc" ? " ▲" : " ▼"}</span>{/if}
                    </button>
                  {:else}{c.label}{/if}
                </th>
              {/each}
            </tr>
          </thead>
          <tbody>
            <tr class="spacer" style:height="{first * ROW}px" aria-hidden="true"></tr>
            {#each visible as i (i)}
              {@const q = at(i)}
              {#if q}
                {@const tint = rowTint(q, sources)}
                <tr
                  data-row
                  class="tint-{tint}"
                  class:focused={i === focus}
                  class:open={openId === q.id}
                  class:picked={selected.has(q.id)}
                  aria-selected={selected.has(q.id)}
                  aria-rowindex={i + 2}
                  onclick={(e) => rowClick(i, q, e)}
                >
                  <td class="pick-col">
                    <input type="checkbox" checked={selected.has(q.id)} aria-label="Select {q.callsign} {q.qso_date}"
                      onclick={(e) => e.stopPropagation()} onchange={() => { toggleSelect(q.id); anchor = i; }} />
                  </td>
                  {#each columns as c (c.id)}
                    {#if c.id === "qsl"}
                      <td class="qsl-col"><span class="qsl-badges">
                        {#each qslBadges(q) as b (b.service)}
                          <span class="qsl-badge {b.mark}" class:qsl-counts={sources.includes(b.service)} title={b.title}>{QSL_SERVICE_LETTER[b.service]}</span>
                        {/each}
                      </span></td>
                    {:else}
                      <td class={c.cls}>{cell(q, c.id)}</td>
                    {/if}
                  {/each}
                </tr>
              {:else}
                <tr class="loading-row" aria-rowindex={i + 2}><td colspan={columns.length + 1}>&nbsp;</td></tr>
              {/if}
            {/each}
            <tr class="spacer" style:height="{Math.max(0, (total ?? 0) - last) * ROW}px" aria-hidden="true"></tr>
          </tbody>
        </table>
      </div>
    {/if}

    <!-- Changing many at once -->
    <div class="selection-bar" class:active={selected.size > 0 || undo !== null}>
      {#if selected.size > 0}
        <span><strong>{fmt(selected.size)}</strong> selected</span>
        {#if selected.size < (total ?? 0)}
          <button class="link" onclick={() => void selectAllMatching()} disabled={selectingAll}>
            {selectingAll ? "Selecting…" : `Select all ${fmt(total ?? 0)}`}
          </button>
        {/if}
        <DropMenu title="QSL cards">
          {#snippet label()}Card{/snippet}
          <div class="menu-list">
            <button class="menu-item" onclick={() => void mark("card", "sent", "Y", "B")}>Sent via the bureau <kbd>S</kbd></button>
            <button class="menu-item" onclick={() => void mark("card", "sent", "Y", "D")}>Sent direct <kbd>D</kbd></button>
            <button class="menu-item" onclick={() => void mark("card", "sent", "Q")}>Queue to send <kbd>Q</kbd></button>
            <button class="menu-item" onclick={() => void mark("card", "rcvd", "R")}>Asked for a card</button>
            <button class="menu-item" onclick={() => void mark("card", "rcvd", "Y")}>Card received <kbd>R</kbd></button>
            <button class="menu-item" onclick={() => void mark("card", "sent", null)}>Clear sent</button>
            <button class="menu-item" onclick={() => void mark("card", "rcvd", null)}>Clear received</button>
          </div>
        </DropMenu>
        <DropMenu title="LoTW">
          {#snippet label()}LoTW{/snippet}
          <div class="menu-list">
            <button class="menu-item" onclick={() => void mark("lotw", "sent", "Y")}>Mark uploaded</button>
            <button class="menu-item" onclick={() => void mark("lotw", "sent", null)}>Mark not uploaded (send again)</button>
            <button class="menu-item" onclick={() => void mark("lotw", "rcvd", "Y")}>Mark confirmed <kbd>L</kbd></button>
            <button class="menu-item" onclick={() => void mark("lotw", "rcvd", null)}>Clear confirmed</button>
          </div>
        </DropMenu>
        <DropMenu title="eQSL">
          {#snippet label()}eQSL{/snippet}
          <div class="menu-list">
            <button class="menu-item" onclick={() => void mark("eqsl", "sent", "Y")}>Mark sent</button>
            <button class="menu-item" onclick={() => void mark("eqsl", "rcvd", "Y")}>Mark received</button>
            <button class="menu-item" onclick={() => void mark("eqsl", "rcvd", null)}>Clear received</button>
          </div>
        </DropMenu>
        <button onclick={() => selected.clear()}>Clear selection</button>
      {/if}
      <span class="grow"></span>
      {#if undo}
        <span class="undo-note">{undo.label}</span>
        <button onclick={() => void undoLast()} disabled={busy}>Undo</button>
      {/if}
    </div>
  </div>

  {#if openQso}
    <LogInspector
      qso={openQso}
      {busy}
      onchange={(changes, what) => void apply([{ id: openQso!.id, changes }], what)}
      ondeleted={() => (openId = null)}
      onclose={() => (openId = null)}
    />
  {/if}
</section>
