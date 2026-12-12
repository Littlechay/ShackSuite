<script lang="ts">
  import PopOutButton from "./PopOutButton.svelte";
  import { onMount, untrack } from "svelte";
  import {
    ApiError,
    spotClock,
    spotMatches,
    spotToEntry,
    subscribeEvents,
    statusPasses,
    NEEDED_TIERS,
    compareStations,
    holdOrder,
    locatorToLatLon,
    spotTier,
    shortCountry,
    stationsFromSpots,
    tierClass,
    type SpottedStation,
    type ClusterSettings,
    type ClusterStatus,
    type Spot,
    type SpotFilter,
    type DxccStatus,
    wsjtDial,
    addSpot,
    spotWithin,
    CLUSTER_NODES,
    findClusterNode,
    bandChoices,
  } from "@shacksuite/ui";
  import { app } from "./state.svelte";
  import NeedTags from "./NeedTags.svelte";
  import StationCard from "./StationCard.svelte";
  import TierKey from "./TierKey.svelte";
  import ViewFooter from "./ViewFooter.svelte";
  import NeedFilterSelect from "./NeedFilterSelect.svelte";
  import { listViewPrefs } from "./viewPrefs.svelte";
  import { propCard, type PropTarget } from "./propCard.svelte";

  const ALL_BANDS = ["160m", "80m", "60m", "40m", "30m", "20m", "17m", "15m", "12m", "10m", "6m", "2m", "70cm"];
  const MODES = ["CW", "SSB", "FT8", "FT4", "FT2", "RTTY", "JS8", "PSK31"];
  const AGES = [
    { minutes: 15, label: "15 minutes" },
    { minutes: 30, label: "30 minutes" },
    { minutes: 60, label: "1 hour" },
    { minutes: 180, label: "3 hours" },
    { minutes: 360, label: "6 hours" },
    { minutes: 1440, label: "24 hours" },
  ];
  /** Most spots kept on screen; older ones scroll away as new ones arrive. */
  const MAX_SPOTS = 500;
  const MAX_LINES = 300;

  let status = $state<ClusterStatus>({ state: "disconnected" });
  let settings = $state<ClusterSettings | null>(null);
  let spots = $state<Spot[]>([]);
  let lines = $state<string[]>([]);
  let error = $state<string | null>(null);
  let settingsOpen = $state(false);
  let saved = $state<string | null>(null);
  let loading = $state(false);

  let dxcc = $state<DxccStatus | null>(null);
  let dxccFile: HTMLInputElement | undefined = $state();
  let dxccBusy = $state(false);

  // Settings form (commands are edited one per line)
  let host = $state("");
  let port = $state("7300");
  let loginCallsign = $state("");
  let autoConnect = $state(false);
  let loginCommands = $state("");
  let retention = $state("24");

  let command = $state("");
  /** True once the user has typed in the settings form, so a reload doesn't overwrite it. */
  let formDirty = false;
  /** Counts status updates pushed by the server, to tell which reply is newest. */
  let pushed = 0;

  // The view and its filters are remembered on this computer.
  const view = listViewPrefs("cluster");
  /** The station's bands, and any already picked. */
  const BANDS = $derived(bandChoices(app.bands, ALL_BANDS, ...view.bands));
  // With no band picked, spots on every band the station works (every band if none are set).
  const filter = $derived<SpotFilter>({
    bands: view.bands.length > 0 ? view.bands : [...app.bands],
    modes: view.modes,
    call: view.call,
    maxAgeMinutes: view.maxAge,
    limit: 300,
  });
  const visible = $derived(spots.filter((s) => statusPasses(s, view.show)));
  /** The card order while the pointer is over the cards, so nothing moves under it. */
  let heldOrder = $state<string[] | null>(null);
  let now = $state(Date.now());
  const home = $derived(app.station?.grid_square ? locatorToLatLon(app.station.grid_square) : null);
  const ageOf = (st: SpottedStation) => Math.max(0, Math.round((now - Date.parse(st.spot.spot_time)) / 1000));
  const cardStations = $derived.by(() => {
    const list = stationsFromSpots(visible, home);
    const sortable = (st: SpottedStation) => ({
      ...st,
      snr: null,
      freq: st.spot.freq_khz,
      ageSeconds: ageOf(st),
    });
    list.sort((a, b) => compareStations(view.sort, sortable(a), sortable(b)));
    return heldOrder ? holdOrder(list, heldOrder, (st) => st.key) : list;
  });
  $effect(() => {
    if (view.layout !== "cards") return;
    const tick = setInterval(() => (now = Date.now()), 30_000);
    return () => clearInterval(tick);
  });
  function km(n: number | null): string {
    return n == null ? "" : `${Math.round(n).toLocaleString("en-GB")} km`;
  }
  /** An FT8 or FT4 spot WSJT-X can be set up for (it is running, and the spot is in an
   *  ordinary passband above the usual dial frequency). */
  const forWsjtx = (s: Spot) => !!app.wsjtx?.connected && !!s.mode && wsjtDial(s.freq_khz, s.mode) !== null;
  /** Sets WSJT-X up for a digital spot; tunes to any other if the radio is connected;
   *  otherwise starts a QSO with it. */
  /** A spot as the station menu wants it. */
  function spotTarget(s: Spot): PropTarget {
    return { call: s.dx_call, heard: s.position, band: s.band, mode: s.mode };
  }

  function primary(s: Spot) {
    if (forWsjtx(s)) void app.workInWsjtx(s);
    else if (app.rig?.link === "connected") void app.tune(s.freq_khz * 1000, s.mode, s.dx_call);
    else log(s);
  }
  const connected = $derived(status.state === "connected");
  const busy = $derived(status.state === "connecting");

  const statusText = $derived.by(() => {
    const where = status.host ? `${status.host}:${status.port}` : "";
    switch (status.state) {
      case "connected":
        return `Connected to ${where} as ${status.callsign}`;
      case "connecting":
        return `Connecting to ${where}…`;
      case "reconnecting":
        return status.message ?? `Reconnecting to ${where}…`;
      default:
        return status.message ?? "Not connected";
    }
  });

  function fail(e: unknown) {
    error = e instanceof ApiError || e instanceof Error ? e.message : String(e);
  }

  /** The listed node the form's address is, if it is one. */
  const chosenNode = $derived(findClusterNode(host, port));

  /** Fills the address in from the list of nodes. */
  function pickNode(event: Event) {
    const node = CLUSTER_NODES.find((n) => n.call === (event.currentTarget as HTMLSelectElement).value);
    if (!node) return;
    host = node.host;
    port = String(node.port);
    formDirty = true;
  }

  function showSettings(s: ClusterSettings) {
    settings = s;
    host = s.host;
    port = String(s.port);
    loginCallsign = s.login_callsign ?? "";
    autoConnect = s.auto_connect ?? false;
    loginCommands = (s.login_commands ?? []).join("\n");
    retention = String(s.retention_hours);
  }

  async function loadSpots() {
    const api = app.api;
    loading = true;
    try {
      const list = await api.listSpots(filter);
      if (api === app.api) spots = list.spots;
    } catch (e) {
      fail(e);
    } finally {
      loading = false;
    }
  }

  async function loadAll() {
    const api = app.api;
    error = null;
    try {
      const [s, st, dx] = await Promise.all([
        api.getClusterSettings(),
        api.getClusterStatus(),
        api.getDxccStatus(),
      ]);
      if (api !== app.api) return;
      dxcc = dx;
      if (!formDirty) showSettings(s);
      settings = s;
      status = st;
      // First visit with no node chosen: open the settings so the next step is obvious.
      if (!s.host) settingsOpen = true;
    } catch (e) {
      fail(e);
    }
  }

  // Reload the list when the server changes (and once on arrival).
  $effect(() => {
    void app.serverUrl;
    if (app.connected) untrack(() => void loadAll());
  });

  // Reload the list when a filter changes; typing in the callsign box waits for a pause.
  $effect(() => {
    void [view.bands.join(), app.bands.join(), view.modes.join(), view.call, view.maxAge];
    if (!app.connected) return;
    const wait = setTimeout(() => untrack(() => void loadSpots()), 250);
    return () => clearTimeout(wait);
  });

  // Live updates.
  onMount(() => {
    const stop = subscribeEvents(app.serverUrl, {
      onStatus: (s) => {
        pushed++;
        status = s;
      },
      onSpot: (spot) => {
        // Spots a node lists for sh/dx arrive this way too, and can be older than the
        // period shown; they go in their place by time, not at the top.
        if (!spotMatches(spot, filter) || !spotWithin(spot, view.maxAge)) return;
        spots = addSpot(spots, spot, MAX_SPOTS);
      },
      onLine: (l) => {
        lines = [...lines, l.text].slice(-MAX_LINES);
      },
    });
    // Keep "worked" marks fresh as the log changes.
    return stop;
  });

  // When a QSO is logged the worked marks change, so reload.
  $effect(() => {
    void app.logVersion;
    if (app.connected) untrack(() => void loadSpots());
  });

  async function toggleConnection() {
    error = null;
    try {
      const before = pushed;
      const next = connected || status.state === "reconnecting" || busy
        ? await app.api.clusterDisconnect()
        : await app.api.clusterConnect();
      // A status pushed while the request was in flight is newer than this reply.
      if (pushed === before) status = next;
    } catch (e) {
      fail(e);
    }
  }

  async function saveSettings(event: SubmitEvent) {
    event.preventDefault();
    error = saved = null;
    try {
      const stored = await app.api.putClusterSettings({
        host: host.trim(),
        port: Number(port),
        login_callsign: loginCallsign.trim() || null,
        auto_connect: autoConnect,
        login_commands: loginCommands.split("\n").map((c) => c.trim()).filter(Boolean),
        retention_hours: Number(retention),
      });
      showSettings(stored);
      formDirty = false;
      saved = connected
        ? "Saved. The new settings apply the next time you connect."
        : "Saved.";
    } catch (e) {
      fail(e);
    }
  }

  async function sendCommand(event: SubmitEvent) {
    event.preventDefault();
    const text = command.trim();
    if (!text) return;
    error = null;
    try {
      lines = [...lines, `> ${text}`].slice(-MAX_LINES);
      await app.api.clusterCommand(text);
      command = "";
    } catch (e) {
      fail(e);
    }
  }

  function toggleMode(mode: string) {
    view.modes = view.modes.includes(mode) ? view.modes.filter((m) => m !== mode) : [...view.modes, mode];
  }

  function toggleBand(band: string) {
    view.bands = view.bands.includes(band) ? view.bands.filter((b) => b !== band) : [...view.bands, band];
  }

  async function loadDxcc(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    error = null;
    dxccBusy = true;
    try {
      dxcc = await app.api.putDxccCty(await file.text());
      await loadSpots();
    } catch (e) {
      fail(e);
    } finally {
      dxccBusy = false;
    }
  }

  function log(spot: Spot) {
    app.logSpot(spotToEntry(spot));
  }

  // A narrow screen (half a laptop, the companion strip) folds the mode and band chips into
  // one button, so the spots get the room.
  let panelWidth = $state(1200);
  let filtersOpen = $state(false);
  const foldFilters = $derived(panelWidth < 720);
  const filterSummary = $derived(
    [
      view.modes.length ? `${view.modes.length} mode${view.modes.length === 1 ? "" : "s"}` : "all modes",
      view.bands.length ? `${view.bands.length} band${view.bands.length === 1 ? "" : "s"}` : "all bands",
    ].join(" · "),
  );
</script>

<section class="panel" bind:clientWidth={panelWidth}>
  <div class="panel-head">
    <h2>DX Cluster</h2>
    <div class="cluster-status" class:ok={connected} class:wait={busy || status.state === "reconnecting"}>
      <span class="dot"></span>
      <span>{statusText}</span>
    </div>
    <div class="head-actions">
      <PopOutButton view="cluster" />
      <button onclick={() => (settingsOpen = !settingsOpen)} aria-expanded={settingsOpen}>
        Node settings
      </button>
      <button
        class={connected ? "" : "primary"}
        onclick={toggleConnection}
        disabled={!app.connected || (!connected && !busy && status.state !== "reconnecting" && !settings?.host)}
      >
        {connected || busy || status.state === "reconnecting" ? "Disconnect" : "Connect"}
      </button>
    </div>
  </div>

  {#if error}
    <p class="banner error" role="alert">{error}</p>
  {/if}

  {#if settingsOpen}
    <form class="cluster-settings" onsubmit={saveSettings} oninput={() => (formDirty = true)}>
      <label class="wide">
        Node
        <select value={chosenNode?.call ?? ""} onchange={pickNode}>
          <option value="">Another node: type its address below</option>
          {#each CLUSTER_NODES as n (n.call)}
            <option value={n.call}>{n.call} ({n.about})</option>
          {/each}
        </select>
      </label>
      <label>
        Node host
        <input bind:value={host} placeholder="the cluster's address" autocomplete="off" spellcheck="false" />
      </label>
      <label>
        Port
        <input class="mono narrow" bind:value={port} inputmode="numeric" autocomplete="off" />
      </label>
      <label>
        Log in as
        <input
          class="mono"
          bind:value={loginCallsign}
          placeholder={app.station?.callsign ?? "your callsign"}
          autocomplete="off"
          spellcheck="false"
        />
      </label>
      <label>
        Keep spots for (hours)
        <input class="mono narrow" bind:value={retention} inputmode="numeric" autocomplete="off" />
      </label>
      <label class="wide">
        Commands to send after logging in (one per line)
        <textarea bind:value={loginCommands} rows="3" placeholder="set/name Chris" spellcheck="false"></textarea>
      </label>
      <label class="check wide">
        <input type="checkbox" bind:checked={autoConnect} />
        Connect automatically when the Shack Server starts
      </label>
      <div class="actions wide">
        <button class="primary" type="submit" disabled={!app.connected}>Save</button>
        {#if saved}<span class="ok-text">{saved}</span>{/if}
        <span class="muted">
          The Shack Server holds the connection, so it stays up whichever app is open.
          If you leave "Log in as" empty, your station callsign is used.
        </span>
      </div>
    </form>
  {/if}

  {#snippet chips()}
    <div class="band-chips" role="group" aria-label="Modes">
      {#each MODES as m (m)}
        <button class="chip" class:on={view.modes.includes(m)} aria-pressed={view.modes.includes(m)} onclick={() => toggleMode(m)}>
          {m}
        </button>
      {/each}
    </div>
    <div class="band-chips" role="group" aria-label="Bands">
      {#each BANDS as b (b)}
        <button class="chip" class:on={view.bands.includes(b)} aria-pressed={view.bands.includes(b)} onclick={() => toggleBand(b)}>
          {b}
        </button>
      {/each}
    </div>
  {/snippet}
  <div class="filters">
    {#if foldFilters}
      <!-- A narrow window: the mode and band chips fold into one button that says what is on. -->
      <details class="filter-fold" bind:open={filtersOpen}>
        <summary title="Modes and bands to show">Filters · {filterSummary} <span aria-hidden="true">▾</span></summary>
        <div class="filter-fold-body">{@render chips()}</div>
      </details>
    {:else}
      {@render chips()}
    {/if}
    <label class="inline">
      Callsign
      <input class="mono narrow-ish" bind:value={view.call} placeholder="VP8*" autocomplete="off" spellcheck="false" />
    </label>
    <label class="inline">
      From the last
      <select bind:value={view.maxAge}>
        {#each AGES as a (a.minutes)}<option value={a.minutes}>{a.label}</option>{/each}
      </select>
    </label>
    <NeedFilterSelect bind:value={view.show} />
    <div class="view-controls">
      {#if view.layout === "cards"}
        <label class="inline">
          Sort by
          <select bind:value={view.sort}>
            <option value="need">Most needed</option>
            <option value="frequency">Frequency</option>
            <option value="distance">Furthest away</option>
            <option value="recent">Most recently spotted</option>
          </select>
        </label>
      {:else}
        <label class="check inline-check">
          <input type="checkbox" bind:checked={view.compact} />
          Compact rows
        </label>
      {/if}
      <div class="segmented" role="group" aria-label="Show spots as">
        <button aria-pressed={view.layout === "table"} onclick={() => (view.layout = "table")}>Table</button>
        <button aria-pressed={view.layout === "cards"} onclick={() => (view.layout = "cards")}>Stations</button>
      </div>
    </div>
  </div>

  {#if view.layout === "cards"}
    <div
      class="card-wrap"
      role="list"
      aria-label="Spotted stations"
      onpointerenter={() => (heldOrder = cardStations.map((st) => st.key))}
      onpointerleave={() => (heldOrder = null)}
    >
      <div class="cards">
        {#each cardStations as st (st.key)}
          {@const s = st.spot}
          {#snippet activity()}
            <span>{[s.band, s.mode].filter(Boolean).join(" ")}</span>
            <span>{spotClock(s)}{st.count > 1 ? ` · ${st.count} spots` : ""}</span>
          {/snippet}
          <div role="listitem">
            <StationCard
              call={st.call}
              tier={st.tier}
              needs={st.needs}
              figure={s.freq_khz.toFixed(1)}
              figureTitle="Frequency, kHz"
              left={shortCountry(s.country)}
              leftTitle={s.country ?? ""}
              right={(s.position?.source === "dxcc" && st.distanceKm != null ? "≈" : "") + km(st.distanceKm)}
              {activity}
              old={ageOf(st) > 15 * 60}
              watch={s.watch}
              suspect={s.suspect}
              action={forWsjtx(s)
                ? `Set ${app.wsjtx?.program ?? "WSJT-X"} up for ${s.dx_call} (double-click to log)${s.comment ? `\n${s.comment}` : ""}`
                : app.rig?.link === "connected"
                ? `Tune to ${s.dx_call} (double-click to log)${s.comment ? `\n${s.comment}` : ""}`
                : `Start a QSO with ${s.dx_call}${s.comment ? `\n${s.comment}` : ""}`}
              onclick={() => primary(s)}
              ondblclick={() => log(s)}
              oncontextmenu={(e) => propCard.openMenu(e, spotTarget(s))}
              path={{ band: s.band, mode: s.mode, at: s.position }}
            />
          </div>
        {:else}
          <p class="cards-empty">{loading ? "Loading…" : "No spots match the filters."}</p>
        {/each}
      </div>
    </div>
  {:else}
  <div class="table-wrap spots">
    <table class="log" class:compact={view.compact}>
      <thead>
        <tr>
          <th>UTC</th><th>DX</th><th>Country</th><th>Freq (kHz)</th><th>Band</th><th>Mode</th>
          <th>Spotter</th><th>Comment</th><th>Status</th><th></th>
        </tr>
      </thead>
      <tbody>
        {#each visible as s (s.id)}
          {@const tier = spotTier(s)}
          <tr class="{s.status} {tierClass(tier)}" class:needed-tier={NEEDED_TIERS.includes(tier)} class:suspect={!!s.suspect} ondblclick={() => log(s)} oncontextmenu={(e) => propCard.openMenu(e, spotTarget(s))}>
            <td class="mono">{spotClock(s)}</td>
            <td class="call mono">{s.dx_call}</td>
            <td class="country" title={s.country ?? ""}>{shortCountry(s.country)}</td>
            <td class="mono right">{s.freq_khz.toFixed(1)}</td>
            <td>{s.band ?? ""}</td>
            <td>{s.mode ?? ""}</td>
            <td class="mono">{s.spotter ?? ""}</td>
            <td class="comment">{s.comment ?? ""}</td>
            <td>
              <NeedTags {tier} needs={s.needs ?? []} max={view.compact ? 3 : 4} short={view.compact} watch={s.watch} suspect={s.suspect} />
            </td>
            <td class="spot-actions">
              {#if forWsjtx(s)}
                <button
                  onclick={() => void app.workInWsjtx(s)}
                  title="Set {app.wsjtx?.program ?? 'WSJT-X'} up for {s.dx_call}: {s.mode}, the usual dial frequency, {s.dx_call} as DX Call, Rx on its signal"
                  >{app.wsjtx?.program ?? "WSJT-X"}</button
                >
              {:else if app.rig?.link === "connected"}
                <button
                  onclick={() => void app.tune(s.freq_khz * 1000, s.mode, s.dx_call)}
                  title="Tune the radio to {s.freq_khz.toFixed(1)} kHz{s.mode ? ` ${s.mode}` : ''}"
                  >Tune</button
                >
              {/if}
              <button onclick={() => log(s)} title="Start a QSO with {s.dx_call}">Log</button>
            </td>
          </tr>
        {:else}
          <tr>
            <td colspan="10" class="empty">
              {#if loading}
                Loading…
              {:else if !connected && spots.length === 0}
                No spots yet. Choose a node under Node settings, then Connect.
              {:else}
                No spots match. Spots appear here as they arrive.
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
  {/if}
  <ViewFooter id="cluster">
    {#snippet alert()}
      {#if dxcc && !dxcc.loaded}
        <span class="warn-text">No DXCC data is loaded, so there are no countries or needs.</span>
      {/if}
    {/snippet}
    <TierKey />
    <p class="muted note">
      Double-click a spot, or press Log, to start a QSO with it. The coloured bar and tags say what the
      station would add: a new country, a country you haven't had confirmed, a country new on this band
      or mode, or something new for another award (zone, state, grid, prefix, island, summit or park).
      <button class="link help-link" onclick={() => app.openHelp("12-statuses-and-colours", "station-tiers")}>More on what the colours mean</button>
    </p>
    <p class="muted note dxcc">
      {#if dxcc?.loaded}
        DXCC data: {dxcc.entities} entities, loaded {dxcc.loaded_at?.slice(0, 10)}.
      {:else}
        No DXCC data is loaded, so there is no country or ATNO, and statuses are judged by
        callsign. Download Big CTY (<code>cty.dat</code> or <code>cty.csv</code>) from country-files.com and load it.
        <button class="link help-link" onclick={() => app.openHelp("04-dx-cluster", "country-data-ctydat")}>How?</button>
      {/if}
      <button type="button" disabled={dxccBusy} onclick={() => dxccFile?.click()}>
        {dxcc?.loaded ? "Replace cty data…" : "Load cty.dat or cty.csv…"}
      </button>
      <input
        type="file"
        accept=".dat,.csv,.txt,text/plain"
        hidden
        bind:this={dxccFile}
        onchange={loadDxcc}
        aria-label="Choose cty.dat"
      />
    </p>

    <details class="feed">
      <summary>Node console ({lines.length} lines)</summary>
      <pre class="console" aria-label="Raw lines from the node">{lines.join("\n")}</pre>
      <form class="command" onsubmit={sendCommand}>
        <input
          class="mono"
          bind:value={command}
          placeholder="Send a command, for example sh/dx 20"
          disabled={!connected}
          autocomplete="off"
          spellcheck="false"
          aria-label="Cluster command"
        />
        <button type="submit" disabled={!connected || !command.trim()}>Send</button>
      </form>
    </details>
  </ViewFooter>
</section>
