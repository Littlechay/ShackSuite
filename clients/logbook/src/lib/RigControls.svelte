<!--
  The radio's controls beyond frequency and mode: bands, VFOs and split, RIT and XIT, receive
  and transmit settings, antennas and FM repeater settings. Which ones appear comes from the
  server's description of the radio (the rig state's `features`, from Hamlib), so each radio
  shows only what it has. A control the radio can't report back is drawn dashed: it shows what
  the Logbook last set, which the radio's own knobs may since have changed.
-->
<script lang="ts">
  import {
    controlsInGroup,
    dcsLabel,
    formatFreq,
    formatOffset,
    levelText,
    OFFSET_STEPS,
    rigBands,
    rigOn,
    rigSetting,
    SPLIT_OFFSETS,
    type RigFuncFeature,
    type RigLevelFeature,
    type RigOffsetFeature,
  } from "@shacksuite/ui";
  import { app } from "./state.svelte";

  const rig = $derived(app.rig);
  const f = $derived(rig?.features ?? null);
  const connected = $derived(rig?.link === "connected");
  /** The control being changed, so its button waits for the radio. */
  let busy = $state<string | null>(null);

  async function set(id: string, value: number | null = null, text: string | null = null) {
    busy = id;
    try {
      await app.api.setRigControl(id, value, text);
    } catch (e) {
      app.showNotice(`Couldn't change that on the radio: ${e instanceof Error ? e.message : String(e)}`, 10, true);
    } finally {
      busy = null;
    }
  }

  const bands = $derived(rigBands(f, app.bands, rig?.band));
  const receive = $derived(controlsInGroup(f, "receive"));
  const transmit = $derived(controlsInGroup(f, "transmit"));
  const general = $derived(controlsInGroup(f, "general"));
  const hasVfo = $derived(!!f && (f.vfos.length > 0 || f.vfo_ops.length > 0 || !!f.split));
  const hasOffsets = $derived(!!f && (!!f.rit || !!f.xit));

  const splitOn = $derived(rigOn(rig, "split"));
  const splitFreq = $derived(rigSetting(rig, "split_freq")?.value ?? null);

  /** Whether any control shown can't be read back, for the note under the controls. */
  const anyUnread = $derived.by(() => {
    if (!f) return false;
    return (
      [...f.funcs, ...(f.fm?.funcs ?? [])].some((x) => !x.read) ||
      f.levels.some((l) => !l.read) ||
      (!!f.split && !f.split.read) ||
      (!!f.rit && !f.rit.read) ||
      (!!f.xit && !f.xit.read) ||
      (!!f.antennas && !f.antennas.read) ||
      (!!f.fm && (!f.fm.shift_read || !f.fm.ctcss_read))
    );
  });

  const UNREAD = "The radio can't report this setting: it shows what the Logbook last set.";

  function rangeValue(level: RigLevelFeature): number {
    return rigSetting(rig, level.id)?.value ?? level.min;
  }

  // The repeater offset, typed in MHz.
  let offsetText = $state("");
</script>

{#snippet toggle(feature: RigFuncFeature)}
  {@const on = rigOn(rig, feature.id)}
  <button
    class="rig-toggle"
    class:unread={!feature.read}
    aria-pressed={on === true}
    disabled={!connected || busy === feature.id}
    title={feature.read ? "" : UNREAD}
    onclick={() => void set(feature.id, on ? 0 : 1)}
  >
    {feature.label}
  </button>
{/snippet}

{#snippet level(level: RigLevelFeature)}
  {@const setting = rigSetting(rig, level.id)}
  <div class="rig-level" class:unread={!level.read} title={level.read ? "" : UNREAD}>
    <span class="rig-level-name">{level.label}</span>
    {#if level.choices.length > 0 && level.choices.length <= 4}
      <span class="segmented" role="group" aria-label={level.label}>
        {#each level.choices as c (c.value)}
          <button
            aria-pressed={setting?.value === c.value}
            disabled={!connected || busy === level.id}
            onclick={() => void set(level.id, c.value)}>{c.label}</button
          >
        {/each}
      </span>
    {:else if level.choices.length > 0}
      <select
        aria-label={level.label}
        value={setting?.value ?? ""}
        disabled={!connected || busy === level.id}
        onchange={(e) => void set(level.id, Number(e.currentTarget.value))}
      >
        {#if setting?.value == null}<option value="">—</option>{/if}
        {#each level.choices as c (c.value)}<option value={c.value}>{c.label}</option>{/each}
      </select>
    {:else}
      <input
        type="range"
        aria-label={level.label}
        min={level.min}
        max={level.max}
        step={level.step}
        value={rangeValue(level)}
        disabled={!connected}
        onchange={(e) => void set(level.id, Number(e.currentTarget.value))}
      />
      <span class="mono rig-level-value">{levelText(level, setting?.value)}</span>
    {/if}
  </div>
{/snippet}

{#snippet offset(name: "rit" | "xit", feature: RigOffsetFeature)}
  {@const setting = rigSetting(rig, name)}
  {@const hz = setting?.value ?? null}
  {@const on = rigOn(rig, `${name}_on`)}
  <div class="rig-offset" class:unread={!feature.read} title={feature.read ? "" : UNREAD}>
    <span class="rig-level-name">{name.toUpperCase()}</span>
    <span class="mono rig-offset-value" class:muted={on === false}>{hz == null ? "—" : formatOffset(hz)}</span>
    {#if feature.toggle}
      <button
        class="rig-toggle"
        class:unread={!feature.toggle_read}
        aria-pressed={on === true}
        disabled={!connected || busy === `${name}_on`}
        title={feature.toggle_read ? "" : UNREAD}
        onclick={() => void set(`${name}_on`, on ? 0 : 1)}>{on ? "On" : "Off"}</button
      >
    {/if}
    <span class="rig-steps">
      {#each OFFSET_STEPS as step (step)}
        <button
          disabled={!connected || busy === name}
          aria-label="{name.toUpperCase()} {step > 0 ? 'up' : 'down'} {Math.abs(step)} Hz"
          onclick={() => void set(name, Math.max(-feature.max_hz, Math.min(feature.max_hz, (hz ?? 0) + step)))}
          >{step > 0 ? "+" : "−"}{Math.abs(step)}</button
        >
      {/each}
      <button disabled={!connected || busy === name} onclick={() => void set(name, 0)}>Clear</button>
    </span>
  </div>
{/snippet}

{#if f && rig && rig.link !== "off"}
  {#if bands.length > 0}
    <div class="rig-bands" role="group" aria-label="Band">
      {#each bands as band (band)}
        <button
          aria-pressed={rig.band === band}
          disabled={!connected || busy === "band"}
          title="Go to {band}: where the radio was last on it"
          onclick={() => void set("band", null, band)}>{band}</button
        >
      {/each}
    </div>
  {/if}

  <div class="rig-cards">
    {#if hasVfo}
      <section class="rig-card" aria-labelledby="rig-vfo">
        <h3 id="rig-vfo">VFO and split</h3>
        {#if f.vfos.length > 0 || f.vfo_ops.length > 0}
          <div class="rig-row">
            {#if f.vfos.length > 0}
              <span class="segmented" role="group" aria-label="VFO">
                {#each f.vfos as v (v.value)}
                  <button
                    aria-pressed={rig.vfo === v.value}
                    disabled={!connected || busy === "vfo"}
                    onclick={() => void set("vfo", null, v.value)}>{v.label}</button
                  >
                {/each}
              </span>
            {/if}
            {#each f.vfo_ops as op (op.value)}
              <button disabled={!connected || busy === "vfo_op"} onclick={() => void set("vfo_op", null, op.value)}
                >{op.label}</button
              >
            {/each}
          </div>
        {/if}
        {#if f.split}
          <div class="rig-row" class:unread={!f.split.read} title={f.split.read ? "" : UNREAD}>
            <button
              class="rig-toggle"
              class:unread={!f.split.read}
              aria-pressed={splitOn === true}
              disabled={!connected || busy === "split"}
              onclick={() => void set("split", splitOn ? 0 : 1)}>Split</button
            >
            {#if f.split.set_freq}
              <span class="rig-steps" role="group" aria-label="Transmit above the receive frequency">
                {#each SPLIT_OFFSETS as off (off)}
                  <button
                    disabled={!connected || busy === "split_offset"}
                    title="Transmit {off / 1000} kHz above the receive frequency"
                    onclick={() => void set("split_offset", off)}>Up {off / 1000}</button
                  >
                {/each}
              </span>
            {/if}
            <span
              class="mono rig-tx-freq"
              class:muted={splitOn !== true}
              class:unread-box={!f.split.read_freq}
              title={f.split.read_freq ? "" : UNREAD}
            >
              TX {splitOn && splitFreq ? formatFreq(splitFreq) : "—"}
            </span>
          </div>
        {/if}
      </section>
    {/if}

    {#if hasOffsets}
      <section class="rig-card" aria-labelledby="rig-offsets">
        <h3 id="rig-offsets">RIT and XIT</h3>
        {#if f.rit}{@render offset("rit", f.rit)}{/if}
        {#if f.xit}{@render offset("xit", f.xit)}{/if}
      </section>
    {/if}

    {#if receive.funcs.length > 0 || receive.levels.length > 0}
      <section class="rig-card" aria-labelledby="rig-receive">
        <h3 id="rig-receive">Receive</h3>
        {#each receive.levels as l (l.id)}{@render level(l)}{/each}
        {#if receive.funcs.length > 0}
          <div class="rig-row">{#each receive.funcs as x (x.id)}{@render toggle(x)}{/each}</div>
        {/if}
      </section>
    {/if}

    {#if transmit.funcs.length > 0 || transmit.levels.length > 0 || f.tune}
      <section class="rig-card" aria-labelledby="rig-transmit">
        <h3 id="rig-transmit">Transmit</h3>
        {#each transmit.levels as l (l.id)}{@render level(l)}{/each}
        <div class="rig-row">
          {#each transmit.funcs as x (x.id)}{@render toggle(x)}{/each}
          {#if f.tune}
            <button
              class="rig-tune"
              disabled={!connected || busy === "vfo_op"}
              title="Starts the radio's antenna tuner. The radio transmits while it tunes."
              onclick={() => void set("vfo_op", null, "TUNE")}>Tune ATU (transmits)</button
            >
          {/if}
        </div>
      </section>
    {/if}

    {#if general.funcs.length > 0 || f.antennas}
      <section class="rig-card" aria-labelledby="rig-general">
        <h3 id="rig-general">Antenna and lock</h3>
        {#if f.antennas}
          {@const ant = rigSetting(rig, "ant")}
          <div class="rig-level" class:unread={!f.antennas.read} title={f.antennas.read ? "" : UNREAD}>
            <span class="rig-level-name">Antenna</span>
            <span class="segmented" role="group" aria-label="Antenna">
              {#each f.antennas.choices as a (a.value)}
                <button
                  aria-pressed={ant?.value === Number(a.value)}
                  disabled={!connected || busy === "ant"}
                  onclick={() => void set("ant", Number(a.value))}>{a.label}</button
                >
              {/each}
            </span>
          </div>
        {/if}
        {#if general.funcs.length > 0}
          <div class="rig-row">{#each general.funcs as x (x.id)}{@render toggle(x)}{/each}</div>
        {/if}
      </section>
    {/if}

    {#if f.fm}
      {@const fm = f.fm}
      <section class="rig-card" aria-labelledby="rig-fm">
        <h3 id="rig-fm">FM repeater</h3>
        {#if fm.shift}
          {@const shift = rigSetting(rig, "rptr_shift")?.text ?? null}
          <div class="rig-level" class:unread={!fm.shift_read} title={fm.shift_read ? "" : UNREAD}>
            <span class="rig-level-name">Shift</span>
            <span class="segmented" role="group" aria-label="Repeater shift">
              {#each [["-", "−"], ["none", "Simplex"], ["+", "+"]] as [value, label] (value)}
                <button
                  aria-pressed={shift === value}
                  disabled={!connected || busy === "rptr_shift"}
                  onclick={() => void set("rptr_shift", null, value)}>{label}</button
                >
              {/each}
            </span>
          </div>
        {/if}
        {#if fm.offset}
          {@const offs = rigSetting(rig, "rptr_offs")?.value ?? null}
          <form
            class="rig-level"
            class:unread={!fm.offset_read}
            onsubmit={(e) => {
              e.preventDefault();
              const mhz = Number(offsetText.replace(",", "."));
              if (Number.isFinite(mhz) && mhz >= 0 && mhz < 100) void set("rptr_offs", Math.round(mhz * 1e6));
              offsetText = "";
            }}
          >
            <label class="rig-level-name" for="rig-offs">Offset</label>
            <input
              id="rig-offs"
              class="mono rig-small-input"
              bind:value={offsetText}
              placeholder={offs != null ? (offs / 1e6).toFixed(3) : "0.600"}
              disabled={!connected}
            />
            <span class="muted">MHz</span>
          </form>
        {/if}
        {#if fm.ctcss_tones_hz.length > 0}
          {@const tone = rigSetting(rig, "ctcss_tone")}
          <div class="rig-level" class:unread={!fm.ctcss_read} title={fm.ctcss_read ? "" : UNREAD}>
            <label class="rig-level-name" for="rig-ctcss">CTCSS</label>
            <select
              id="rig-ctcss"
              value={tone?.value ?? ""}
              disabled={!connected || busy === "ctcss_tone"}
              onchange={(e) => void set("ctcss_tone", Number(e.currentTarget.value))}
            >
              {#if tone?.value == null}<option value="">—</option>{/if}
              {#each fm.ctcss_tones_hz as t (t)}<option value={t}>{t.toFixed(1)} Hz</option>{/each}
            </select>
          </div>
        {/if}
        {#if fm.dcs_codes.length > 0}
          {@const code = rigSetting(rig, "dcs_code")}
          <div class="rig-level" class:unread={!fm.dcs_read} title={fm.dcs_read ? "" : UNREAD}>
            <label class="rig-level-name" for="rig-dcs">DCS</label>
            <select
              id="rig-dcs"
              value={code?.value ?? ""}
              disabled={!connected || busy === "dcs_code"}
              onchange={(e) => void set("dcs_code", Number(e.currentTarget.value))}
            >
              {#if code?.value == null}<option value="">—</option>{/if}
              {#each fm.dcs_codes as c (c)}<option value={c}>{dcsLabel(c)}</option>{/each}
            </select>
          </div>
        {/if}
        {#if fm.funcs.length > 0}
          <div class="rig-row">{#each fm.funcs as x (x.id)}{@render toggle(x)}{/each}</div>
        {/if}
      </section>
    {/if}
  </div>

  {#if anyUnread}
    <p class="muted note rig-unread-note">
      <span class="rig-unread-key" aria-hidden="true"></span> Dashed controls are ones this radio can't report through
      Hamlib: they show what the Logbook last set, so a change made on the radio itself won't show.
    </p>
  {/if}
{/if}
