<script lang="ts">
  import { onMount } from "svelte";
  import { utcDate, utcTime } from "@shacksuite/ui";
  import { app } from "./lib/state.svelte";
  import LogView from "./lib/LogView.svelte";
  import EntryView from "./lib/EntryView.svelte";
  import ImportView from "./lib/ImportView.svelte";
  import SettingsView from "./lib/SettingsView.svelte";

  const tabs = [
    { id: "log", label: "Log" },
    { id: "entry", label: "New QSO" },
    { id: "adif", label: "Import / Export" },
    { id: "settings", label: "Settings" },
  ] as const;
  type TabId = (typeof tabs)[number]["id"];

  let tab = $state<TabId>("log");
  let now = $state(new Date());

  onMount(() => {
    void app.refresh();
    const poll = setInterval(() => void app.refresh(), 5000);
    const clock = setInterval(() => (now = new Date()), 1000);
    return () => {
      clearInterval(poll);
      clearInterval(clock);
    };
  });
</script>

<header class="topbar">
  <div class="brand">
    <span class="brand-name">Shack Suite</span>
    <span class="brand-app">Logbook</span>
  </div>

  <div class="tabs" role="tablist" aria-label="Views">
    {#each tabs as t (t.id)}
      <button
        role="tab"
        aria-selected={tab === t.id}
        class:active={tab === t.id}
        onclick={() => (tab = t.id)}>{t.label}</button
      >
    {/each}
  </div>

  <div class="status">
    {#if app.station}
      <span class="callsign">{app.station.callsign}</span>
    {/if}
    <span class="clock" title="Current UTC time">{utcDate(now)} {utcTime(now)} UTC</span>
    <span
      class="conn"
      class:ok={app.connection.state === "ok"}
      class:down={app.connection.state === "down"}
      title={app.connection.state === "down" ? app.connection.message : app.serverUrl}
    >
      <span class="dot"></span>
      {#if app.connection.state === "ok"}
        Server {app.connection.health.server_version}
      {:else if app.connection.state === "down"}
        Server not reachable
      {:else}
        Connecting…
      {/if}
    </span>
  </div>
</header>

<main>
  {#if app.connection.state === "down"}
    <div class="banner error" role="alert">
      {app.connection.message}
      <span class="hint">Start it with <code>cargo run -p shack-server</code>, or change the address in Settings.</span>
    </div>
  {/if}

  {#if tab === "log"}
    <LogView />
  {:else if tab === "entry"}
    <EntryView />
  {:else if tab === "adif"}
    <ImportView />
  {:else}
    <SettingsView />
  {/if}
</main>
