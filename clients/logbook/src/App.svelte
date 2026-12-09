<script lang="ts">
  import { onMount, untrack } from "svelte";
  import BrandMark from "./lib/BrandMark.svelte";
  import { toggleFullscreen } from "./lib/fullscreen";
  import { bandForFreq, expireCallers, noteCaller, spotWithin, subscribeEvents, utcDate, utcTime, type Position } from "@shacksuite/ui";
  import { alertForStation, playCallAlert } from "./lib/alerts.svelte";
  import { ptt } from "./lib/ptt.svelte";
  import RadioView from "./lib/RadioView.svelte";
  import { formatFreq } from "@shacksuite/ui";
  import { app } from "./lib/state.svelte";
  import LogView from "./lib/LogView.svelte";
  import EntryView from "./lib/EntryView.svelte";
  import ImportView from "./lib/ImportView.svelte";
  import SettingsView from "./lib/SettingsView.svelte";
  import ClusterView from "./lib/ClusterView.svelte";
  import WsjtxView from "./lib/WsjtxView.svelte";
  import TxBar from "./lib/TxBar.svelte";
  import MapView from "./lib/MapView.svelte";
  import AwardsView from "./lib/AwardsView.svelte";
  import HelpView from "./lib/HelpView.svelte";
  import { chapterForTab } from "./lib/help/chapters";
  import type { TabId } from "./lib/state.svelte";
  import OpsPanel from "./lib/OpsPanel.svelte";
  import StationMenu from "./lib/StationMenu.svelte";
  import PropagationCard from "./lib/PropagationCard.svelte";
  import { layout, wideEnough } from "./lib/layoutPrefs.svelte";
  import { position } from "./lib/position.svelte";
  import { batched } from "./lib/batch";
  // The QSO being entered lives for the whole session, so spots can be sent to it from any
  // screen.
  import "./lib/qsoDraft.svelte";

  let windowWidth = $state(window.innerWidth);
  let windowHeight = $state(window.innerHeight);
  /** Where the operating panel goes now: its setting, with `auto` decided by the window. */
  const panelPlace = $derived(
    layout.place === "auto" ? (wideEnough(windowWidth, windowHeight) ? "right" : "bottom") : layout.place,
  );
  const panelAcross = $derived(panelPlace === "top" || panelPlace === "bottom");
  const panelFirst = $derived(panelPlace === "left" || panelPlace === "top");

  /** Screens that fill the window, with their own list or map scrolling inside. */
  const FILL_TABS: TabId[] = ["log", "cluster", "wsjtx", "map", "help"];

  /** The operating panel shows on every screen but the Log, which is for working on the log
   *  and gets the whole window, unless it is asked for there too. */
  const panelShown = $derived(app.tab === "log" ? layout.panel && layout.panelOnLog : layout.panel);
  function togglePanel() {
    if (app.tab === "log") {
      if (panelShown) layout.panelOnLog = false;
      else {
        layout.panel = true;
        layout.panelOnLog = true;
      }
    } else layout.panel = !layout.panel;
  }

  const tabs = [
    { id: "log", label: "Log" },
    { id: "entry", label: "New QSO" },
    { id: "cluster", label: "DX Cluster" },
    { id: "map", label: "Map" },
    { id: "awards", label: "Awards" },
    { id: "wsjtx", label: "WSJT-X" },
    { id: "radio", label: "Radio" },
    { id: "adif", label: "Import / Export" },
    { id: "settings", label: "Settings" },
    { id: "help", label: "Help" },
  ] as const;

  function choose(id: (typeof tabs)[number]["id"]) {
    if (id === "help" && app.tab !== "help") app.helpReturn = app.tab;
    app.tab = id;
  }

  /** F1: the manual's chapter for this screen, or back from the manual to the screen.
   *  F2: the operating panel. F11: full screen. */
  function keydown(event: KeyboardEvent) {
    ptt.keydown(event);
    if (event.key === "F11") {
      event.preventDefault();
      toggleFullscreen().catch((e) => app.showNotice(`Couldn't change full screen: ${e instanceof Error ? e.message : e}`, 6, true));
      return;
    }
    if (event.key === "F2") {
      // Shows or hides the operating panel.
      event.preventDefault();
      togglePanel();
      return;
    }
    if (event.key !== "F1") return;
    event.preventDefault();
    if (app.tab === "help") app.closeHelp();
    else app.openHelp(chapterForTab(app.tab));
  }

  let now = $state(new Date());

  // Following this computer's position for the station's locator, when chosen.
  $effect(() => {
    void [app.connected, position.following];
    untrack(() => position.sync());
  });

  // The meter's TX clock ticks every second while transmitting.
  $effect(() => {
    if (app.txSince === null) return;
    const id = setInterval(() => (app.txNow = Date.now()), 1000);
    return () => clearInterval(id);
  });

  // Where heard stations are, noted a period's decodes at a time.
  const heardBatch = batched<{ call: string; position?: Position | null }>((list) => app.noteHeard(list));

  // Contacts logged by another program (WSJT-X) change the log while we are looking at it.
  $effect(() =>
    subscribeEvents(app.serverUrl, {
      onQsoLogged: (q) => {
        app.bumpLog();
        if (q.callsign) {
          app.wsLogged = { call: q.callsign.toUpperCase(), at: Date.now() };
          app.noteFinished(q.callsign);
        }
        const what = [q.band, q.mode].filter(Boolean).join(" ");
        app.showNotice(`${q.added ? "Logged" : "Updated"} ${q.callsign ?? "a QSO"}${what ? ` (${what})` : ""} from WSJT-X`);
      },
      // Details filled in from QRZ.com after WSJT-X logged a QSO.
      onQsoUpdated: () => app.bumpLog(),
      onLogChanged: () => app.bumpLog(),
      onSolar: (indices) => {
        app.solar = indices;
      },
      onRigState: (state) => {
        app.rig = state;
        const keyed = state.link === "connected" && state.ptt;
        if (keyed && app.txSince === null) app.txSince = app.txNow = Date.now();
        if (!keyed) app.txSince = null;
        if (state.link !== "connected") ptt.release();
      },
      onWsjtxStatus: (link) => {
        const before = app.working;
        app.wsjtx = link;
        // Moving on from a station ends that contact: its last messages aren't a call.
        if (before && before !== app.working) app.noteFinished(before);
        // Answering a caller makes it the DX call: it's no longer news.
        app.callers = expireCallers(app.callers, app.working, Date.now(), app.finishedCalls());
      },
      onWsjtxDecode: (decode) => {
        const r = noteCaller(app.callers, decode, app.working, Date.now(), app.finishedCalls());
        if (r.callers.length > 0 || app.callers.length > 0) {
          app.callers = r.callers;
          // No sound during a contact; the card waits until it is over.
          if (r.isNew && !app.inQso) playCallAlert();
        }
        // A new country, another country need or a watched station, heard: not one calling
        // us (that has its own sound), the one being worked, or ourselves.
        const heard = decode.heard;
        if (heard) heardBatch.push(heard);
        const own = (app.wsjtx?.status?.de_call || app.station?.callsign || "").toUpperCase();
        if (heard && !decode.to_me && !decode.off_air && heard.call !== app.working && heard.call !== own) {
          const dial = app.wsjtx?.status?.dial_freq_hz;
          alertForStation({
            call: heard.call,
            band: dial ? bandForFreq(dial / 1e6) : null,
            tier: heard.tier,
            watch: heard.watch,
          });
        }
      },
      onSpot: (spot) => {
        // Spots listed for sh/dx are history, not news: only recent ones sound an alert.
        if (!spotWithin(spot, 10)) return;
        alertForStation({ call: spot.dx_call, band: spot.band, tier: spot.tier, watch: spot.watch });
      },
    }),
  );

  // The WSJT-X link and the radio as they stand when the server is (re)connected; events keep
  // them current.
  $effect(() => {
    if (!app.connected) return;
    const api = app.api;
    void api.getRigState().then(
      (state) => {
        if (api === app.api) app.rig = state;
      },
      () => {},
    );
    void api.getWsjtxStatus().then(
      (link) => {
        if (api === app.api) app.wsjtx = link;
      },
      () => {},
    );
  });

  /** Answers a caller in WSJT-X, as a double-click on its message there would. */
  function answer(call: string) {
    void app.callInWsjtx(call);
  }

  function dismiss(call: string) {
    app.callers = app.callers.filter((c) => c.call !== call);
  }

  onMount(() => {
    void app.refresh();
    const poll = setInterval(() => void app.refresh(), 5000);
    const clock = setInterval(() => {
      now = new Date();
      if (app.callers.length > 0) {
        const left = expireCallers(app.callers, app.working, Date.now(), app.finishedCalls());
        if (left.length !== app.callers.length) app.callers = left;
      }
    }, 1000);
    return () => {
      clearInterval(poll);
      clearInterval(clock);
    };
  });
</script>

<svelte:window
  onkeydown={keydown}
  onkeyup={ptt.keyup}
  onblur={ptt.blur}
  bind:innerWidth={windowWidth}
  bind:innerHeight={windowHeight}
/>

<header class="topbar">
  <div class="brand">
    <BrandMark height={18} />
    <span class="brand-name">Shack Suite</span>
    <span class="brand-app">Logbook</span>
  </div>

  <div class="tabs" role="tablist" aria-label="Views">
    {#each tabs as t (t.id)}
      <button
        role="tab"
        aria-selected={app.tab === t.id}
        class:active={app.tab === t.id}
        title={t.id === "help" ? "The manual (F1 opens the page for the screen you are on)" : undefined}
        onclick={() => choose(t.id)}>{t.label}</button
      >
    {/each}
  </div>

  <div class="status">
    <!-- With the operating panel shown, the radio and the clock are there instead. Stop TX is in
         the transmit strip below, on every screen. -->
    {#if !panelShown && app.rig && app.rig.link !== "off"}
      <button
        class="rig-readout"
        class:tx={app.rig.ptt}
        class:down={app.rig.link !== "connected"}
        onclick={() => (app.tab = "radio")}
        title={app.rig.link === "connected" ? "The radio: open the Radio screen" : (app.rig.message ?? "The radio isn't connected")}
      >
        {#if app.rig.link === "connected" && app.rig.freq_hz}
          <span class="mono">{formatFreq(app.rig.freq_hz)}</span>
          <span>{app.rig.rig_mode ?? ""}</span>
          {#if app.rig.ptt}<span class="tx-badge">TX</span>{/if}
        {:else}
          <span>Radio: {app.rig.link === "connecting" ? "connecting…" : "not connected"}</span>
        {/if}
      </button>
    {/if}
    {#if app.station}
      <span class="callsign">{app.station.callsign}</span>
    {/if}
    {#if !panelShown}
      <span class="clock" title="Current UTC time, {utcDate(now)}"><span class="clock-date">{utcDate(now)}</span>{utcTime(now)} UTC</span>
    {/if}
    <button
      class="panel-toggle"
      aria-pressed={panelShown}
      onclick={togglePanel}
      title={panelShown
        ? "Hide the operating panel (F2)"
        : app.tab === "log"
          ? "Show the operating panel on the Log too (F2). It's hidden here to give the log the room"
          : "Show the operating panel: log form, radio and clock (F2)"}
      >Panel</button
    >
    <span
      class="conn"
      class:ok={app.connection.state === "ok"}
      class:down={app.connection.state === "down"}
      title={app.connection.state === "down" ? app.connection.message : app.serverUrl}
    >
      <span class="dot"></span>
      <span class="conn-text">
        {#if app.connection.state === "ok"}
          Server {app.connection.health.server_version}
        {:else if app.connection.state === "down"}
          Server not reachable
        {:else}
          Connecting…
        {/if}
      </span>
    </span>
  </div>
</header>

<TxBar />

<!-- Short messages float over the screen, so nothing moves when one comes or goes. -->
<div class="toasts" aria-live="polite">
  <!-- Stations calling you, while no contact is going on: during one, they wait. -->
  {#if app.callers.length > 0 && !app.inQso}
    <div class="caller-alert" role="alert" aria-label="Stations calling you">
      {#each app.callers.slice(0, 3) as c (c.call)}
        <div class="caller">
          <span class="caller-label">Calling you</span>
          <strong class="mono caller-call">{c.call}</strong>
          <span class="mono caller-msg">“{c.message}”</span>
          <span class="mono">{c.snr > 0 ? "+" : ""}{c.snr} dB</span>
          <span class="muted">{c.time.slice(0, 5)}Z{c.country ? ` · ${c.country}` : ""}</span>
          <span class="grow"></span>
          <button class="primary" onclick={() => answer(c.call)} title="Reply in WSJT-X, as double-clicking the message there would">
            Answer
          </button>
          {#if app.tab !== "map"}
            <button onclick={() => (app.tab = "map")}>Show on map</button>
          {/if}
          <button class="dismiss" onclick={() => dismiss(c.call)} aria-label="Dismiss the alert for {c.call}">×</button>
        </div>
      {/each}
      {#if app.callers.length > 3}
        <div class="muted caller-more">and {app.callers.length - 3} more</div>
      {/if}
    </div>
  {/if}
  {#if app.notice}
    <div class="toast {app.noticeIsError ? 'error' : 'ok'}" role={app.noticeIsError ? "alert" : "status"}>
      <span class="toast-text">{app.notice}</span>
      <button class="dismiss" onclick={() => (app.notice = null)} aria-label="Dismiss the message">×</button>
    </div>
  {/if}
</div>

<div class="workspace" class:across={panelAcross}>
{#if panelShown && panelFirst}<OpsPanel shape={panelAcross ? "across" : "side"} />{/if}
<main class:fill={FILL_TABS.includes(app.tab)}>
  {#if app.connection.state === "down"}
    <div class="banner error" role="alert">
      {app.connection.message}
      <span class="hint">With Shack Suite installed, close the Logbook and open it again to restart the server. Otherwise start the server yourself, or change the address in Settings.</span>
    </div>
  {/if}

  {#if app.tab === "log"}
    <LogView />
  {:else if app.tab === "entry"}
    <EntryView />
  {:else if app.tab === "cluster"}
    <ClusterView />
  {:else if app.tab === "map"}
    <MapView />
  {:else if app.tab === "awards"}
    <AwardsView />
  {:else if app.tab === "wsjtx"}
    <WsjtxView />
  {:else if app.tab === "radio"}
    <RadioView />
  {:else if app.tab === "adif"}
    <ImportView />
  {:else if app.tab === "help"}
    <HelpView />
  {:else}
    <SettingsView />
  {/if}
</main>
{#if panelShown && !panelFirst}<OpsPanel shape={panelAcross ? "across" : "side"} />{/if}
</div>

<!-- Over every screen: the menu a right-click on a station opens, and the card it leads to. -->
<PropagationCard />
<StationMenu />
