<!--
  Settings: PSK Reporter. One switch, saved at once; the server then follows reports of the
  station callsign on PSK Reporter's live feed, and the map can plot them.
-->
<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { subscribeEvents, type PskReporterStatus } from "@shacksuite/ui";
  import { app } from "./state.svelte";

  let enabled = $state(false);
  let status = $state<PskReporterStatus | null>(null);
  let busy = $state(false);
  let problem = $state<string | null>(null);

  async function load() {
    const api = app.api;
    try {
      const [settings, s] = await Promise.all([api.getPskReporterSettings(), api.getPskReporterStatus()]);
      if (api !== app.api) return;
      enabled = settings.enabled;
      status = s;
      problem = null;
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    }
  }

  $effect(() => {
    void app.serverUrl;
    if (app.connected) untrack(() => void load());
  });

  onMount(() => subscribeEvents(app.serverUrl, { onPskStatus: (s) => (status = s) }));

  async function toggle(on: boolean) {
    busy = true;
    problem = null;
    try {
      enabled = (await app.api.putPskReporterSettings({ enabled: on })).enabled;
    } catch (e) {
      enabled = !on;
      problem = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  const call = $derived(app.station?.callsign || "");

  const described = $derived.by(() => {
    if (!status) return "";
    switch (status.state) {
      case "off":
        return "Off.";
      case "no_callsign":
        return "Waiting for your callsign: add it under Station above.";
      case "connecting":
        return `Connecting to PSK Reporter for ${status.callsign}…`;
      case "connected": {
        const n = status.reports;
        const latest = status.last_report ? `, latest at ${status.last_report.slice(11, 16)} UTC` : "";
        return `Connected, following ${status.callsign}. ${n === 0 ? "No reports yet in the last two hours" : `${n} report${n === 1 ? "" : "s"} in the last two hours${latest}`}.`;
      }
      case "retrying":
        return `Can't reach PSK Reporter: ${status.message ?? "no reason given"}. Trying again shortly.`;
      default:
        return "";
    }
  });
</script>

<section class="panel">
  <div class="panel-head"><h2>PSK Reporter</h2></div>
  <label class="check">
    <input type="checkbox" checked={enabled} disabled={busy || !app.connected} onchange={(e) => void toggle(e.currentTarget.checked)} />
    Show who hears my signal on the map, from PSK Reporter's live feed
  </label>
  <p class="muted note">
    Stations running WSJT-X, WS, JTDX, fldigi and the like report the stations they decode to PSK Reporter, usually
    within a few minutes. With this on, the Shack Server follows the reports of
    <strong class="mono">{call || "your station callsign"}</strong>, and the map's <em>PSK Reporter</em> source plots
    the stations that heard you. You must be transmitting for there to be any. Reports are kept for two hours and
    never added to the log; only your callsign is sent, to ask for its reports.
    <button type="button" class="link help-link" onclick={() => app.openHelp("05-map", "psk-reporter")}>More</button>
  </p>
  {#if status}
    <p class:error-text={status.state === "retrying"} aria-live="polite">{described}</p>
    <p class="muted credit-line">{status.credit}</p>
  {/if}
  {#if problem}<p class="error-text">{problem}</p>{/if}
</section>
