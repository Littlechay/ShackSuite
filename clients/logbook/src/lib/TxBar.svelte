<!--
  The transmit strip under the top bar, on every screen and in every layout. It is always there
  and always the same height, so nothing on the screen moves when transmitting starts or stops:
  only what is written in it changes.

  From the left: the state (TX, Tx enabled, Decoding, Idle, RX), where (WSJT-X's dial frequency
  and mode, or the radio's), the station being worked with Log…, the message being sent, and at
  the right Stop TX and After this one, whose place is kept while WSJT-X is connected.
-->
<script lang="ts">
  import { formatDial, formatFreq } from "@shacksuite/ui";
  import { app } from "./state.svelte";
  import StopTx from "./StopTx.svelte";

  const ws = $derived(app.wsjtx?.connected ? app.wsjtx.status : null);
  const program = $derived(app.wsjtx?.program ?? "WSJT-X");
  const rig = $derived(app.rig?.link === "connected" ? app.rig : null);

  /** On the air: WSJT-X transmitting, or the radio keyed by anyone. */
  const onAir = $derived(!!ws?.transmitting || !!rig?.ptt);
  const state = $derived<"tx" | "armed" | "rx" | "none">(
    onAir ? "tx" : ws?.tx_enabled ? "armed" : ws || rig ? "rx" : "none",
  );
  const stateText = $derived.by(() => {
    if (state === "tx") return "TX";
    if (state === "armed") return "Tx enabled";
    if (ws) return ws.decoding ? "Decoding" : "Idle";
    if (rig) return "RX";
    return "";
  });

  /** `0:12`: how long the radio has been keyed, when the radio link says so. */
  const elapsed = $derived.by(() => {
    if (state !== "tx" || app.txSince === null) return "";
    const s = Math.max(0, Math.floor((app.txNow - app.txSince) / 1000));
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
  });

  const where = $derived.by(() => {
    if (ws?.dial_freq_hz) return `${formatDial(ws.dial_freq_hz)} MHz ${ws.mode ?? ""}`.trim();
    if (rig?.freq_hz) return `${formatFreq(rig.freq_hz)} ${rig.rig_mode ?? ""}`.trim();
    return "";
  });

  const idleText = $derived.by(() => {
    const link = app.wsjtx;
    if (link?.listener === "listening" && !link.connected) return `Waiting for ${program}`;
    if (app.rig && app.rig.link !== "off" && !rig) return "Radio not connected";
    return "No transmitter linked";
  });

  /** Opens the station WSJT-X is working in the log form. */
  function logCurrent() {
    if (!ws?.dx_call) return;
    app.logSpot({
      callsign: ws.dx_call,
      freq: ws.dial_freq_hz ? formatDial(ws.dial_freq_hz) : "",
      mode: ws.mode || undefined,
      grid: ws.dx_grid || undefined,
    });
  }
</script>

<div class="tx-bar {state}" role="region" aria-label="Transmitter">
  {#if state === "none"}
    <span class="tx-idle muted">{idleText}</span>
  {:else}
    <span class="tx-state" role="status" aria-live="polite">
      {#if state === "tx"}<span class="visually-hidden">Transmitting</span>{/if}<span
        class="tx-pill"
        aria-hidden={state === "tx"}>{stateText}</span
      >{#if elapsed}<span class="mono tx-time">{elapsed}</span>{/if}
    </span>
    {#if where}
      <span class="tx-where mono" title={ws ? `${program}'s dial frequency` : "The radio"}>{where}</span>
    {/if}
    {#if ws?.dx_call}
      <span class="tx-working">
        Working <strong class="mono">{ws.dx_call}</strong>{#if ws.dx_grid}&nbsp;<span class="muted mono">{ws.dx_grid}</span>{/if}
      </span>
      <button class="tx-log" onclick={logCurrent} title="Open {ws.dx_call} in the log form">Log…</button>
    {/if}
    <span class="tx-message mono" title={ws?.tx_message ?? ""}>{ws?.tx_message ?? ""}</span>
    <StopTx reserve />
  {/if}
</div>
