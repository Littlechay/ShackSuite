<script lang="ts">
  import { onMount, untrack } from "svelte";
  import {
    ACTIVITY_LABEL,
    ApiError,
    NEEDED_TIERS,
    compareStations,
    decodePasses,
    decodeTier,
    formatDial,
    holdOrder,
    isCallable,
    locatorToLatLon,
    stationsFromDecodes,
    subscribeEvents,
    tierClass,
    type DecodeFilter,
    type HeardStation,
    type WsjtxDecode,
    type WsjtxLink,
  } from "@shacksuite/ui";
  import { app } from "./state.svelte";
  import NeedTags from "./NeedTags.svelte";
  import StationCard from "./StationCard.svelte";
  import TierKey from "./TierKey.svelte";
  import { ListViewPrefs } from "./viewPrefs.svelte";

  /** Most decodes kept on screen. */
  const MAX_DECODES = 300;

  let link = $state<WsjtxLink | null>(null);
  let decodes = $state<WsjtxDecode[]>([]);
  let error = $state<string | null>(null);
  let settingsOpen = $state(false);
  let saved = $state<string | null>(null);
  let show = $state<DecodeFilter>("all");

  // Settings form
  let enabled = $state(true);
  let bindAddress = $state("127.0.0.1");
  let port = $state("2237");
  /** True once the user has typed in the form, so a reload doesn't overwrite it. */
  let formDirty = false;

  const view = new ListViewPrefs("wsjtx");
  /** Ticks each second while cards are shown, for "15 s ago". */
  let now = $state(new Date());
  /** The card order while the pointer is over the cards, so nothing moves under it. */
  let heldOrder = $state<string[] | null>(null);

  const connected = $derived(link?.connected === true);
  const visible = $derived(decodes.filter((d) => decodePasses(d, show)));

  /** Seconds in a transmit period, from the mode WSJT-X reports. */
  const period = $derived(link?.status?.mode === "FT4" ? 7.5 : link?.status?.mode === "FT2" ? 3.75 : 15);
  const home = $derived(app.station?.grid_square ? locatorToLatLon(app.station.grid_square) : null);

  const stations = $derived.by(() => {
    const all = stationsFromDecodes(decodes, {
      now,
      ownCall: app.station?.callsign ?? "",
      home,
      maxAgeSeconds: period * 8,
    });
    const shown = all.filter((st) => {
      if (view.callableOnly && !isCallable(st.activity)) return false;
      if (show === "cq") return st.activity === "cq";
      if (show === "needed") return NEEDED_TIERS.includes(st.tier) && isCallable(st.activity);
      return true;
    });
    const sortable = (st: HeardStation) => ({ ...st, freq: null });
    // A station calling you always comes first.
    shown.sort(
      (a, b) =>
        Number(b.activity === "calling_you") - Number(a.activity === "calling_you") ||
        compareStations(view.sort, sortable(a), sortable(b)),
    );
    return heldOrder ? holdOrder(shown, heldOrder, (st) => st.call) : shown;
  });

  $effect(() => {
    if (view.layout !== "cards") return;
    const tick = setInterval(() => (now = new Date()), 1000);
    return () => clearInterval(tick);
  });

  function signed(n: number): string {
    return n > 0 ? `+${n}` : String(n);
  }
  function km(n: number | null): string {
    return n == null ? "" : `${Math.round(n).toLocaleString("en-GB")} km`;
  }
  function ago(seconds: number): string {
    return seconds < 60 ? `${seconds} s` : `${Math.floor(seconds / 60)} min`;
  }
  const dial = $derived(link?.status?.dial_freq_hz ? formatDial(link.status.dial_freq_hz) : null);

  const statusText = $derived.by(() => {
    if (!link) return "Checking…";
    if (link.listener === "disabled") return "Listener is off";
    if (link.listener === "error") return link.message ?? "Could not listen";
    if (!connected) return `Waiting for WSJT-X… (${link.message ?? "listening"})`;
    const where = dial ? ` — ${dial} MHz ${link.status?.mode ?? ""}` : "";
    return `${link.program ?? "WSJT-X"} ${link.version ?? ""} connected${where}`;
  });

  function fail(e: unknown) {
    error = e instanceof Error ? e.message : String(e);
  }

  async function loadLive() {
    const api = app.api;
    try {
      const [l, d] = await Promise.all([api.getWsjtxStatus(), api.getWsjtxDecodes()]);
      if (api !== app.api) return;
      link = l;
      decodes = d;
    } catch (e) {
      fail(e);
    }
  }

  async function loadAll() {
    const api = app.api;
    error = null;
    try {
      const s = await api.getWsjtxSettings();
      if (api !== app.api) return;
      if (!formDirty) {
        enabled = s.enabled;
        bindAddress = s.bind_address;
        port = String(s.port);
      }
      await loadLive();
    } catch (e) {
      fail(e);
    }
  }

  // Load when the server changes (and once on arrival).
  $effect(() => {
    void app.serverUrl;
    if (app.connected) untrack(() => void loadAll());
  });

  onMount(() => {
    return subscribeEvents(app.serverUrl, {
      onWsjtxStatus: (l) => (link = l),
      onWsjtxDecode: (d) => {
        decodes = [d, ...decodes].slice(0, MAX_DECODES);
      },
      onWsjtxClear: () => (decodes = []),
      onOpen: () => void loadLive(),
    });
  });

  async function saveSettings(event: SubmitEvent) {
    event.preventDefault();
    error = saved = null;
    try {
      const stored = await app.api.putWsjtxSettings({
        enabled,
        bind_address: bindAddress.trim(),
        port: Number(port),
      });
      enabled = stored.enabled;
      bindAddress = stored.bind_address;
      port = String(stored.port);
      formDirty = false;
      saved = "Saved.";
    } catch (e) {
      error = e instanceof ApiError ? e.message : String(e);
    }
  }

  /** The station's own callsign, so its own messages (echoed in replies) aren't offered. */
  const ownCall = $derived((app.station?.callsign ?? "").toUpperCase());

  /** The station that sent a decode, if it can be called (not ourselves). */
  function caller(d: WsjtxDecode): string | null {
    const call = d.heard?.call;
    if (!call || call === ownCall || call.split("/").includes(ownCall)) return null;
    return call;
  }

  /** The station the operator is working, as WSJT-X reports it. */
  function logCurrent() {
    const s = link?.status;
    if (!s?.dx_call) return;
    app.logSpot({
      callsign: s.dx_call,
      freq: s.dial_freq_hz ? formatDial(s.dial_freq_hz) : "",
      mode: s.mode || undefined,
      grid: s.dx_grid || undefined,
    });
  }
</script>

<section class="panel">
  <div class="panel-head">
    <h2>WSJT-X</h2>
    <div
      class="cluster-status"
      class:ok={connected}
      class:wait={link?.listener === "listening" && !connected}
    >
      <span class="dot"></span>
      <span>{statusText}</span>
    </div>
    <div class="head-actions">
      <button onclick={() => (settingsOpen = !settingsOpen)} aria-expanded={settingsOpen}>
        Listener settings
      </button>
    </div>
  </div>

  {#if error}
    <p class="banner error" role="alert">{error}</p>
  {/if}

  {#if link?.listener === "listening" && !connected && !settingsOpen && decodes.length === 0}
    <p class="muted note">
      In WSJT-X open <strong>File → Settings → Reporting</strong>, and under <strong>UDP Server</strong>
      set the address to <code>127.0.0.1</code> and the port to <code>{port}</code>. Contacts you log in
      WSJT-X then appear in the Log by themselves.
      <button class="link help-link" onclick={() => app.openHelp("06-wsjtx", "setting-up")}>More on setting up</button>
    </p>
  {/if}

  {#if settingsOpen}
    <form class="cluster-settings" onsubmit={saveSettings} oninput={() => (formDirty = true)}>
      <label class="check wide">
        <input type="checkbox" bind:checked={enabled} />
        Listen for WSJT-X
      </label>
      <label>
        Listen on address
        <input class="mono" bind:value={bindAddress} autocomplete="off" spellcheck="false" />
      </label>
      <label>
        UDP port
        <input class="mono narrow" bind:value={port} inputmode="numeric" autocomplete="off" />
      </label>
      <p class="muted wide">
        <code>127.0.0.1</code> accepts WSJT-X on this computer only. Use <code>0.0.0.0</code> to accept it from
        another computer on your network; anyone on that network could then add QSOs, so only do that on a
        network you trust. In WSJT-X, set Reporting → UDP Server to this server's address and the same port.
      </p>
      <div class="actions wide">
        <button class="primary" type="submit" disabled={!app.connected}>Save</button>
        {#if saved}<span class="ok-text">{saved}</span>{/if}
      </div>
    </form>
  {/if}

  {#if connected && link?.status}
    {@const s = link.status}
    <div class="now">
      <span class="tag" class:atno={s.transmitting}>{s.transmitting ? "Transmitting" : s.decoding ? "Decoding" : "Idle"}</span>
      <span>{dial} MHz {s.mode}</span>
      {#if s.dx_call}
        <span>
          Working <strong class="mono">{s.dx_call}</strong>{s.dx_grid ? ` (${s.dx_grid})` : ""}
          <button onclick={logCurrent}>Log…</button>
        </span>
      {/if}
      {#if s.tx_message}<span class="muted mono">{s.tx_message}</span>{/if}
    </div>
  {/if}

  <div class="filters">
    <label class="inline">
      Show
      <select bind:value={show}>
        <option value="all">{view.layout === "cards" ? "All stations" : "All decodes"}</option>
        <option value="cq">{view.layout === "cards" ? "Stations calling CQ" : "CQ calls only"}</option>
        <option value="needed">Stations I need (new for an award, and free to call)</option>
      </select>
    </label>
    <div class="view-controls">
      {#if view.layout === "cards"}
        <label class="inline">
          Sort by
          <select bind:value={view.sort}>
            <option value="need">Most needed</option>
            <option value="signal">Strongest signal</option>
            <option value="distance">Furthest away</option>
            <option value="audio">Audio frequency</option>
            <option value="recent">Most recently heard</option>
          </select>
        </label>
        <label class="check inline-check">
          <input type="checkbox" bind:checked={view.callableOnly} />
          Free to call only
        </label>
      {:else}
        <label class="check inline-check">
          <input type="checkbox" bind:checked={view.compact} />
          Compact rows
        </label>
      {/if}
      <div class="segmented" role="group" aria-label="Show decodes as">
        <button aria-pressed={view.layout === "table"} onclick={() => (view.layout = "table")}>Table</button>
        <button aria-pressed={view.layout === "cards"} onclick={() => (view.layout = "cards")}>Stations</button>
      </div>
    </div>
  </div>

  {#if view.layout === "cards"}
    <div
      class="card-wrap"
      role="list"
      aria-label="Stations heard"
      onpointerenter={() => (heldOrder = stations.map((st) => st.call))}
      onpointerleave={() => (heldOrder = null)}
    >
      <div class="cards">
        {#each stations as st (st.call)}
          {#snippet activity()}
            <span class="act {st.activity}">{ACTIVITY_LABEL[st.activity]}</span>
            <span>{st.df} Hz · {ago(st.ageSeconds)}</span>
          {/snippet}
          <div role="listitem">
            <StationCard
              call={st.call}
              tier={st.tier}
              needs={st.needs}
              figure={signed(st.snr)}
              figureTitle="Signal report, dB"
              left={st.heard.country ?? ""}
              right={km(st.distanceKm) || (st.heard.grid ?? "")}
              {activity}
              busy={st.activity === "busy"}
              old={st.ageSeconds > period * 2}
              toMe={st.activity === "calling_you"}
              action={`Call ${st.call} in ${link?.program ?? "WSJT-X"}`}
              onclick={() => void app.callInWsjtx(st.call)}
            />
          </div>
        {:else}
          <p class="cards-empty">
            {#if !connected}
              Stations appear here once WSJT-X is connected.
            {:else if decodes.length}
              No stations heard in the last few periods match what you have chosen to show.
            {:else}
              No decodes yet. Each station heard gets a card here.
            {/if}
          </p>
        {/each}
      </div>
    </div>
    <TierKey />
  {:else}
  <div class="table-wrap spots">
    <table class="log" class:compact={view.compact}>
      <thead>
        <tr>
          <th>UTC</th><th class="num">SNR</th><th class="num">DT</th><th class="num">Hz</th>
          <th>Message</th><th>Country</th><th>Status</th><th></th>
        </tr>
      </thead>
      <tbody>
        {#each visible as d, i (`${d.time}-${d.df}-${d.message}-${i}`)}
          {@const status = d.heard?.status ?? d.status}
          {@const tier = d.heard || status ? decodeTier(d) : null}
          {@const call = caller(d)}
          <tr
            class="{status ?? ''} {tier ? tierClass(tier) : ''}"
            class:needed-tier={tier && NEEDED_TIERS.includes(tier)}
            class:to-me={d.to_me}
            ondblclick={() => call && void app.callInWsjtx(call)}
          >
            <td class="mono">{d.time.slice(0, 8)}</td>
            <td class="mono num">{d.snr}</td>
            <td class="mono num">{d.dt.toFixed(1)}</td>
            <td class="mono num">{d.df}</td>
            <td class="mono call">{d.message}</td>
            <td class="country">{d.heard?.country ?? d.country ?? ""}</td>
            <td>
              {#if d.to_me}<span class="tag to-me">Calling you</span>{/if}
              {#if tier}<NeedTags {tier} needs={d.heard?.needs ?? []} max={view.compact ? 3 : 4} short={view.compact} />{/if}
            </td>
            <td>
              {#if call}
                <button
                  onclick={() => void app.callInWsjtx(call)}
                  title={d.cq_call ? `Answer ${call}'s CQ in ${link?.program ?? "WSJT-X"}` : `Set up a reply to ${call} in ${link?.program ?? "WSJT-X"}`}
                  >Call</button
                >
              {/if}
            </td>
          </tr>
        {:else}
          <tr>
            <td colspan="8" class="empty">
              {#if connected}
                No decodes yet. They appear here as WSJT-X decodes each period.
              {:else}
                Decodes from WSJT-X appear here once it is connected.
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
  {/if}
  <p class="muted note">
    Contacts you log in {link?.program ?? "WSJT-X"} are added to the Log automatically, and merged if the
    same contact is already there. Status and country are for the station sending each message; the
    coloured bar says what it would add to your log.
    <strong>Call</strong> (or double-click a row) asks {link?.program ?? "WSJT-X"} to answer that station, as
    double-clicking it there would; this needs <em>Accept UDP requests</em> ticked in its Settings,
    Reporting.
    <button class="link help-link" onclick={() => app.openHelp("06-wsjtx", "calling-a-station")}>More on calling</button>
  </p>
</section>
