<script lang="ts">
  import { onMount } from "svelte";
  import { expireCallers, noteCaller, subscribeEvents, utcDate, utcTime } from "@shacksuite/ui";
  import { alertPrefs, playCallAlert } from "./lib/alerts.svelte";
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
  import MapView from "./lib/MapView.svelte";
  import HelpView from "./lib/HelpView.svelte";
  import { chapterForTab } from "./lib/help/chapters";

  const tabs = [
    { id: "log", label: "Log" },
    { id: "entry", label: "New QSO" },
    { id: "cluster", label: "DX Cluster" },
    { id: "map", label: "Map" },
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

  /** F1: the manual's chapter for this screen, or back from the manual to the screen. */
  function keydown(event: KeyboardEvent) {
    ptt.keydown(event);
    if (event.key !== "F1") return;
    event.preventDefault();
    if (app.tab === "help") app.closeHelp();
    else app.openHelp(chapterForTab(app.tab));
  }

  let now = $state(new Date());

  // Contacts logged by another program (WSJT-X) change the log while we are looking at it.
  $effect(() =>
    subscribeEvents(app.serverUrl, {
      onQsoLogged: (q) => {
        app.bumpLog();
        const what = [q.band, q.mode].filter(Boolean).join(" ");
        app.showNotice(`${q.added ? "Logged" : "Updated"} ${q.callsign ?? "a QSO"}${what ? ` (${what})` : ""} from WSJT-X`);
      },
      // Details filled in from QRZ.com after WSJT-X logged a QSO.
      onQsoUpdated: () => app.bumpLog(),
      onRigState: (state) => {
        app.rig = state;
        if (state.link !== "connected") ptt.release();
      },
      onWsjtxStatus: (link) => {
        app.wsjtx = link;
        // Answering a caller makes it the DX call: it's no longer news.
        app.callers = expireCallers(app.callers, app.working);
      },
      onWsjtxDecode: (decode) => {
        const r = noteCaller(app.callers, decode, app.working);
        if (r.callers.length === 0 && app.callers.length === 0) return;
        app.callers = r.callers;
        if (r.isNew && alertPrefs.sound) playCallAlert();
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
        const left = expireCallers(app.callers, app.working);
        if (left.length !== app.callers.length) app.callers = left;
      }
    }, 1000);
    return () => {
      clearInterval(poll);
      clearInterval(clock);
    };
  });
</script>

<svelte:window onkeydown={keydown} onkeyup={ptt.keyup} onblur={ptt.blur} />

<header class="topbar">
  <div class="brand">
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
    {#if app.rig && app.rig.link !== "off"}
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
    <span class="clock" title="Current UTC time, {utcDate(now)}"><span class="clock-date">{utcDate(now)}</span>{utcTime(now)} UTC</span>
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

<main class:full={app.tab === "map" || app.tab === "help"}>
  {#if app.connection.state === "down"}
    <div class="banner error" role="alert">
      {app.connection.message}
      <span class="hint">Start it with <code>cargo run -p shack-server</code>, or change the address in Settings.</span>
    </div>
  {/if}

  {#if app.notice}
    <div class="banner {app.noticeIsError ? 'error' : 'ok'}" role={app.noticeIsError ? "alert" : "status"}>{app.notice}</div>
  {/if}

  {#if app.callers.length > 0}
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

  {#if app.tab === "log"}
    <LogView />
  {:else if app.tab === "entry"}
    <EntryView />
  {:else if app.tab === "cluster"}
    <ClusterView />
  {:else if app.tab === "map"}
    <MapView />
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
