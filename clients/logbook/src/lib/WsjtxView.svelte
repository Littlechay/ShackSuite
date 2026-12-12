<script lang="ts">
  import PopOutButton from "./PopOutButton.svelte";
  import { onMount, untrack } from "svelte";
  import {
    ACTIVITY_LABEL,
    ApiError,
    bandForFreq,
    NEEDED_TIERS,
    compareStations,
    decodePasses,
    decodeActivity,
    decodeTier,
    formatDial,
    holdOrder,
    activityPasses,
    locatorToLatLon,
    needPasses,
    shortCountry,
    stationsFromDecodes,
    subscribeEvents,
    tierClass,
    type HeardStation,
    type WsjtxDecode,
    type WsjtxLink,
  } from "@shacksuite/ui";
  import { app } from "./state.svelte";
  import { propCard } from "./propCard.svelte";
  import { snrTrends } from "./snrTrend.svelte";
  import NeedTags from "./NeedTags.svelte";
  import StationCard from "./StationCard.svelte";
  import TierKey from "./TierKey.svelte";
  import ViewFooter from "./ViewFooter.svelte";
  import NeedFilterSelect from "./NeedFilterSelect.svelte";
  import { batched } from "./batch";
  import { listViewPrefs } from "./viewPrefs.svelte";

  /** A decode's key in the list: the same decode always has the same key, so a new period's
   *  decodes add rows without the old rows being built again. */
  const decodeKey = (d: WsjtxDecode) => `${d.id}|${d.time}|${d.df}|${d.snr}|${d.message}`;

  /** Most decodes kept on screen. */
  const MAX_DECODES = 300;

  let link = $state<WsjtxLink | null>(null);
  /** The band WSJT-X is on, for the station menu's propagation card. */
  const wsjtxBand = $derived(link?.status ? (bandForFreq(link.status.dial_freq_hz / 1e6) ?? null) : null);
  // Replaced, never changed in place, so plain (not deeply reactive) state is enough and far
  // cheaper for 300 decodes.
  let decodes = $state.raw<WsjtxDecode[]>([]);
  let error = $state<string | null>(null);
  let settingsOpen = $state(false);
  let saved = $state<string | null>(null);

  // Settings form
  let enabled = $state(true);
  let highlight = $state<string[]>([]);
  let sendLocator = $state(true);
  const HIGHLIGHTS: { id: string; label: string }[] = [
    { id: "dxcc", label: "New countries" },
    { id: "dxcc_unconfirmed", label: "Countries not yet confirmed" },
    { id: "slot", label: "Countries new on the band or in the mode" },
    { id: "award", label: "New for another award (zone, state, square…)" },
    { id: "watch", label: "The watch list" },
  ];
  let bindAddress = $state("127.0.0.1");
  let port = $state("2237");
  /** True once the user has typed in the form, so a reload doesn't overwrite it. */
  let formDirty = false;

  const view = listViewPrefs("wsjtx");
  /** Ticks each second while cards are shown, for "15 s ago". */
  let now = $state(new Date());
  /** The card order while the pointer is over the cards, so nothing moves under it. */
  let heldOrder = $state<string[] | null>(null);

  const connected = $derived(link?.connected === true);
  const visible = $derived(decodes.filter((d) => decodePasses(d, view.show, view.activity)));
  /** The station WSJT-X is working (its DX Call). */
  const working = $derived(link?.status?.dx_call?.trim().toUpperCase() || null);

  /** Seconds in a transmit period, from the mode WSJT-X reports. */
  const period = $derived(link?.status?.mode === "FT4" ? 7.5 : link?.status?.mode === "FT2" ? 3.75 : 15);
  const home = $derived(app.station?.grid_square ? locatorToLatLon(app.station.grid_square) : null);

  const stations = $derived.by(() => {
    const all = stationsFromDecodes(decodes, {
      now,
      ownCall: app.station?.callsign ?? "",
      home,
      maxAgeSeconds: period * 8,
      // A caller repeats every other period; past three periods without one, it has stopped.
      callingSeconds: period * 3,
      finished: app.finishedCalls(),
    });
    // The station being worked is always shown, whatever the filters say.
    const shown = all.filter(
      (st) =>
        st.call === working ||
        (needPasses(st.tier, st.heard.status, view.show) && activityPasses(st.activity, view.activity)),
    );
    const sortable = (st: HeardStation) => ({ ...st, freq: null });
    // The station being worked comes first, then stations calling you.
    shown.sort(
      (a, b) =>
        Number(b.call === working) - Number(a.call === working) ||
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
        highlight = [...(s.highlight ?? [])];
        sendLocator = s.send_locator ?? true;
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
    // A period's decodes arrive together: add them to the list in one go.
    const incoming = batched<WsjtxDecode>((list) => {
      const have = new Set(decodes.map(decodeKey));
      const fresh = list.filter((d) => !have.has(decodeKey(d))).reverse();
      if (fresh.length) decodes = [...fresh, ...decodes].slice(0, MAX_DECODES);
    });
    const stop = subscribeEvents(app.serverUrl, {
      onWsjtxStatus: (l) => (link = l),
      onWsjtxDecode: (d) => incoming.push(d),
      onWsjtxClear: () => {
        incoming.stop();
        decodes = [];
      },
      onOpen: () => void loadLive(),
    });
    return () => {
      incoming.stop();
      stop();
    };
  });

  async function saveSettings(event: SubmitEvent) {
    event.preventDefault();
    error = saved = null;
    try {
      const stored = await app.api.putWsjtxSettings({
        enabled,
        bind_address: bindAddress.trim(),
        port: Number(port),
        highlight,
        send_locator: sendLocator,
      });
      enabled = stored.enabled;
      bindAddress = stored.bind_address;
      port = String(stored.port);
      highlight = [...(stored.highlight ?? [])];
      sendLocator = stored.send_locator ?? true;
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
      <PopOutButton view="wsjtx" />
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
      <fieldset class="wide ws-control">
        <legend>Control of {link?.program ?? "WSJT-X"} (tick Accept UDP requests in its Settings, Reporting)</legend>
        <span class="muted small wide">Colour these stations in its Band Activity window:</span>
        {#each HIGHLIGHTS as h (h.id)}
          <label class="check">
            <input type="checkbox" value={h.id} bind:group={highlight} />
            <span class="ws-swatch {h.id}" aria-hidden="true"></span>{h.label}
          </label>
        {/each}
        <label class="check wide">
          <input type="checkbox" bind:checked={sendLocator} />
          Keep its locator the same as the station's (for portable, mobile and maritime mobile operating)
        </label>
      </fieldset>
      <div class="actions wide">
        <button class="primary" type="submit" disabled={!app.connected}>Save</button>
        {#if saved}<span class="ok-text">{saved}</span>{/if}
      </div>
    </form>
  {/if}

  <div class="filters one-line">
    <NeedFilterSelect bind:value={view.show} />
    <label class="inline">
      Doing
      <select bind:value={view.activity}>
        <option value="any">Anything</option>
        <option value="free" title="Calling CQ, signing off, or calling you">Free to call</option>
        <option value="cq">Calling CQ</option>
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
            {#if st.call === working}
              <span class="act working">Working</span>
            {:else}
              <span class="act {st.activity}">{ACTIVITY_LABEL[st.activity]}</span>
            {/if}
            <span>{st.df} Hz · {ago(st.ageSeconds)}</span>
          {/snippet}
          <div role="listitem">
            <StationCard
              call={st.call}
              tier={st.tier}
              needs={st.needs}
              figure={signed(st.snr)}
              figureTitle="Signal report, dB"
              left={shortCountry(st.heard.country)}
              leftTitle={st.heard.country ?? ""}
              right={(st.heard.position?.source === "dxcc" && st.distanceKm != null ? "≈" : "") +
                (km(st.distanceKm) || (st.heard.grid ?? ""))}
              {activity}
              busy={st.activity === "busy" && st.call !== working}
              old={st.ageSeconds > period * 2}
              toMe={st.activity === "calling_you" || st.call === working}
              watch={st.heard.watch}
              action={`Call ${st.call} in ${link?.program ?? "WSJT-X"}`}
              onclick={() => void app.callInWsjtx(st.call)}
              oncontextmenu={(e) => propCard.openMenu(e, { call: st.call, heard: st.heard.position, grid: st.heard.grid, band: wsjtxBand, mode: link?.status?.mode })}
              path={{ band: wsjtxBand, mode: link?.status?.mode ?? "FT8", at: st.heard.position }}
              trend={snrTrends.get(st.call)}
              trendBreakMs={period * 6 * 1000}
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
        {#each visible as d (decodeKey(d))}
          {@const status = d.heard?.status ?? d.status}
          {@const tier = d.heard || status ? decodeTier(d) : null}
          {@const call = caller(d)}
          <tr
            class="{status ?? ''} {tier ? tierClass(tier) : ''}"
            class:needed-tier={tier && NEEDED_TIERS.includes(tier)}
            class:to-me={d.to_me}
            class:working={!!working && d.heard?.call === working}
            ondblclick={() => call && void app.callInWsjtx(call)}
            oncontextmenu={(e) => call && propCard.openMenu(e, { call, heard: d.heard?.position, grid: d.heard?.grid, band: wsjtxBand, mode: link?.status?.mode })}
          >
            <td class="mono">{d.time.slice(0, 8)}</td>
            <td class="mono num">{d.snr}</td>
            <td class="mono num">{d.dt.toFixed(1)}</td>
            <td class="mono num">{d.df}</td>
            <td class="mono call">{d.message}</td>
            <td class="country" title={d.heard?.country ?? d.country ?? ""}>{shortCountry(d.heard?.country ?? d.country)}</td>
            <td>
              {#if d.to_me && decodeActivity(d) === "calling_you" && !(working && d.heard?.call === working)}<span
                  class="tag to-me">Calling you</span
                >{/if}
              {#if working && d.heard?.call === working}<span class="tag to-me">Working</span>{/if}
              {#if tier}<NeedTags
                  {tier}
                  needs={d.heard?.needs ?? []}
                  max={view.compact ? 3 : 4}
                  short={view.compact}
                  watch={d.heard?.watch}
                />{/if}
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
  <ViewFooter id="wsjtx">
    <TierKey />
    <p class="muted note">
      Contacts you log in {link?.program ?? "WSJT-X"} are added to the Log automatically, and merged if the
      same contact is already there. Status and country are for the station sending each message; the
      coloured bar says what it would add to your log. On a station card, the small line beside the
      signal report traces that station's signal for as long as you have been hearing it on this band
      (louder is higher; hover it for the figures).
      <strong>Call</strong> (or double-click a row) asks {link?.program ?? "WSJT-X"} to answer that station, as
      double-clicking it there would; this needs <em>Accept UDP requests</em> ticked in its Settings,
      Reporting.
      <button class="link help-link" onclick={() => app.openHelp("06-wsjtx", "calling-a-station")}>More on calling</button>
    </p>
  </ViewFooter>
</section>
