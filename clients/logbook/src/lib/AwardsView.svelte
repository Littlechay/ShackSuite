<!--
  Awards: how far the log has got towards each of the big awards, counting whatever
  confirmations you count. A card per award with rings for worked and confirmed, the next
  milestone and the latest new ones; open one for every target, band by band. LoTW's newest
  confirmations, and milestones reached since you last looked, are celebrated at the top.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import {
    QSL_SERVICES,
    QSL_SERVICE_LABEL,
    bandChoices,
    type AwardProgress,
    type LotwStatus,
    type ProgressAward,
    type ProgressItem,
  } from "@shacksuite/ui";
  import { app } from "./state.svelte";
  import { confirmSources } from "./confirmSources.svelte";
  import { logFilter } from "./logFilter.svelte";
  import IotaFinder from "./IotaFinder.svelte";

  const ALL_BANDS = ["160m", "80m", "60m", "40m", "30m", "20m", "17m", "15m", "12m", "10m", "6m", "2m", "70cm"];
  const MODES = [
    { value: "", label: "Every mode" },
    { value: "cw", label: "CW" },
    { value: "phone", label: "Phone" },
    { value: "digital", label: "Digital" },
  ];
  const BLURB: Record<ProgressAward, string> = {
    dxcc: "Countries on the DXCC list",
    challenge: "DXCC countries band by band, 160 to 6 m",
    waz: "The 40 CQ zones",
    itu: "ITU zones",
    was: "The 50 US states",
    wac: "Every continent",
    wpx: "Callsign prefixes",
    iota: "Island groups",
    pota: "Parks worked",
    sota: "Summits worked",
    grids: "Maidenhead squares",
  };

  let band = $state("");
  /** "Every band", then the station's bands and the one already picked. */
  const BANDS = $derived(["", ...bandChoices(app.bands, ALL_BANDS, band)]);
  let mode = $state("");
  let awards = $state<AwardProgress[] | null>(null);
  let problem = $state<string | null>(null);
  let lotw = $state<LotwStatus | null>(null);

  $effect(() => {
    void app.logVersion;
    void confirmSources.list.join();
    const [b, m] = [band, mode];
    const api = app.api;
    if (!app.connected) return;
    untrack(() => {
      api.getAwardProgress(b || undefined, m || undefined).then(
        (a) => {
          if (api !== app.api) return;
          awards = a;
          problem = null;
          if (!b && !m) celebrate(a);
        },
        (e: unknown) => (problem = e instanceof Error ? e.message : String(e)),
      );
      api.getLotwStatus().then(
        (s) => (lotw = s),
        () => {},
      );
    });
  });

  // ---------------------------------------------------------------------------------------
  // Milestones reached since last time, remembered on this computer.

  const SEEN_KEY = "shacksuite.awardsSeen";
  let cheers = $state<string[]>([]);
  function celebrate(list: AwardProgress[]) {
    let seen: Record<string, number> = {};
    try {
      seen = JSON.parse(localStorage.getItem(SEEN_KEY) ?? "{}") as Record<string, number>;
    } catch {
      // First time.
    }
    const first = Object.keys(seen).length === 0;
    const now: Record<string, number> = {};
    const fresh: string[] = [];
    for (const a of list) {
      const reached = a.milestone_reached ?? 0;
      now[a.award] = reached;
      if (!first && reached > (seen[a.award] ?? 0)) {
        fresh.push(
          a.target && reached === a.target
            ? `${a.name} complete: all ${reached} confirmed!`
            : `${a.name}: ${reached} confirmed!`,
        );
      }
    }
    if (fresh.length) cheers = fresh;
    try {
      localStorage.setItem(SEEN_KEY, JSON.stringify(now));
    } catch {
      // Not saved.
    }
  }

  // ---------------------------------------------------------------------------------------
  // One award opened.

  let open = $state<ProgressAward | null>(null);
  let detail = $state<AwardProgress | null>(null);
  let show = $state<"all" | "missing" | "unconfirmed" | "confirmed">("all");
  let find = $state("");

  $effect(() => {
    const a = open;
    const [b, m] = [band, mode];
    void app.logVersion;
    void confirmSources.list.join();
    if (!a) {
      detail = null;
      return;
    }
    const api = app.api;
    untrack(() => {
      api.getAwardDetail(a, b || undefined, m || undefined).then(
        (d) => {
          if (open === a) detail = d;
        },
        (e: unknown) => (problem = e instanceof Error ? e.message : String(e)),
      );
    });
  });

  const items = $derived.by(() => {
    if (!detail) return [];
    const q = find.trim().toLowerCase();
    return detail.items.filter((i) => {
      const keep =
        show === "all" ||
        (show === "missing" && !i.worked) ||
        (show === "unconfirmed" && i.worked && !i.confirmed) ||
        (show === "confirmed" && i.confirmed);
      return keep && (!q || i.label.toLowerCase().includes(q) || i.key.toLowerCase().includes(q));
    });
  });
  const counts = $derived({
    missing: detail?.items.filter((i) => !i.worked).length ?? 0,
    unconfirmed: detail?.items.filter((i) => i.worked && !i.confirmed).length ?? 0,
    confirmed: detail?.items.filter((i) => i.confirmed).length ?? 0,
  });
  /** The band columns of the open award: the bands anything was worked on, in order. */
  const bandCols = $derived(detail?.bands.map((b) => b.slot) ?? []);

  function bandState(i: ProgressItem, b: string): "c" | "w" | "" {
    return i.bands_confirmed.includes(b) ? "c" : i.bands.includes(b) ? "w" : "";
  }

  /** Shows the QSOs behind a target in the log, where the log can find them. */
  function inLog(i: ProgressItem) {
    if (!detail) return;
    const a = detail.award;
    const search =
      a === "dxcc" || a === "challenge"
        ? `country:${i.label.replace(/\s+/g, "_")}`
        : ["grids", "iota", "pota", "sota"].includes(a)
          ? i.key
          : a === "wpx"
            ? `${i.key}*`
            : "";
    if (!search) return;
    logFilter.clear();
    logFilter.s.search = search;
    if (band) logFilter.s.bands = [band];
    app.tab = "log";
  }
  const canShowInLog = $derived(detail ? !["waz", "itu", "was", "wac"].includes(detail.award) : false);

  function ring(a: AwardProgress) {
    const whole = a.target ?? Math.max(a.next_milestone ?? 0, a.worked, 1);
    const arc = (r: number, n: number) => {
      const c = 2 * Math.PI * r;
      return { c, len: Math.min(1, n / whole) * c };
    };
    return { worked: arc(40, a.worked), confirmed: arc(30, a.confirmed), whole };
  }

  const fmt = (n: number) => n.toLocaleString("en-GB");
  const newest = $derived(lotw?.last_download?.new.slice(0, 6) ?? []);
</script>

<section class="panel awards">
  <div class="panel-head">
    <h2>Awards</h2>
    <div class="awards-controls">
      <label class="inline">
        Band
        <select bind:value={band}>
          {#each BANDS as b (b)}<option value={b}>{b || "Every band"}</option>{/each}
        </select>
      </label>
      <label class="inline">
        Mode
        <select bind:value={mode}>
          {#each MODES as m (m.value)}<option value={m.value}>{m.label}</option>{/each}
        </select>
      </label>
      <div class="counts-as" role="group" aria-label="What counts as confirmed">
        <span class="muted small">Counts:</span>
        {#each QSL_SERVICES as s (s)}
          <button type="button" class="chip" class:on={confirmSources.has(s)} aria-pressed={confirmSources.has(s)}
            title="{QSL_SERVICE_LABEL[s]} confirmations {confirmSources.has(s) ? 'count' : "don't count"} (for the whole program)"
            onclick={() => void confirmSources.toggle(s)}>{QSL_SERVICE_LABEL[s]}</button>
        {/each}
      </div>
    </div>
  </div>

  {#if cheers.length > 0}
    <div class="cheer" role="status">
      <span class="cheer-star" aria-hidden="true">★</span>
      <div>{#each cheers as c (c)}<div>{c}</div>{/each}</div>
      <button class="dismiss" onclick={() => (cheers = [])} aria-label="Dismiss">×</button>
    </div>
  {/if}

  {#if newest.length > 0 && lotw?.last_download}
    <div class="fresh">
      <strong>New on LoTW</strong>
      <span class="muted small">({lotw.last_download.at.slice(0, 10)})</span>
      {#each newest as n (n.id)}
        <span class="fresh-one"><span class="mono">{n.callsign}</span> {n.band ?? ""} {n.mode}{n.country ? ` · ${n.country}` : ""}</span>
      {/each}
      {#if lotw.last_download.confirmed > newest.length}<span class="muted">and {lotw.last_download.confirmed - newest.length} more</span>{/if}
    </div>
  {:else if lotw && !lotw.settings.has_password}
    <p class="muted note">
      Confirmations come from your log's QSL fields. To bring in LoTW confirmations by themselves, set up
      <button class="link" onclick={() => (app.tab = "settings")}>LoTW in Settings</button>.
    </p>
  {/if}

  {#if problem}<p class="banner error">{problem}</p>{/if}

  {#if open && detail}
    <!-- One award, target by target -->
    <div class="award-detail">
      <div class="award-detail-head">
        <button onclick={() => (open = null)}>‹ All awards</button>
        <h3>{detail.name}</h3>
        <span class="muted">
          {fmt(detail.confirmed)} confirmed · {fmt(detail.worked)} worked{detail.target ? ` of ${fmt(detail.target)}` : ""}
          {#if band || mode} · {[band, MODES.find((m) => m.value === mode)?.label].filter(Boolean).join(" ")}{/if}
        </span>
      </div>
      {#if detail.award === "challenge"}
        <p class="muted">DXCC Challenge counts each country once per band. Band by band:</p>
        <table class="log slot-table">
          <thead><tr><th>Band</th><th class="num">Worked</th><th class="num">Confirmed</th><th></th></tr></thead>
          <tbody>
            {#each detail.bands as b (b.slot)}
              <tr>
                <td>{b.slot}</td><td class="num">{b.worked}</td><td class="num">{b.confirmed}</td>
                <td class="bar-cell"><span class="bar"><span class="bar-w" style:width="{(b.worked / Math.max(1, ...detail.bands.map((x) => x.worked))) * 100}%"></span><span class="bar-c" style:width="{(b.confirmed / Math.max(1, ...detail.bands.map((x) => x.worked))) * 100}%"></span></span></td>
              </tr>
            {/each}
          </tbody>
        </table>
      {:else}
        <div class="filters one-line">
          <div class="segmented" role="group" aria-label="Which to show">
            <button aria-pressed={show === "all"} onclick={() => (show = "all")}>All {fmt(detail.items.length)}</button>
            {#if detail.target}<button aria-pressed={show === "missing"} onclick={() => (show = "missing")}>Not worked {fmt(counts.missing)}</button>{/if}
            <button aria-pressed={show === "unconfirmed"} onclick={() => (show = "unconfirmed")}>Worked, not confirmed {fmt(counts.unconfirmed)}</button>
            <button aria-pressed={show === "confirmed"} onclick={() => (show = "confirmed")}>Confirmed {fmt(counts.confirmed)}</button>
          </div>
          <input type="search" class="award-find" bind:value={find} placeholder="Find…" aria-label="Find a target" />
        </div>
        <div class="table-wrap award-table">
          <table class="log">
            <thead>
              <tr>
                <th>{detail.award === "dxcc" ? "Country" : "Target"}</th>
                <th>Status</th>
                {#each bandCols as b (b)}<th class="slot">{b}</th>{/each}
                <th class="slot">CW</th><th class="slot">Ph</th><th class="slot">Dig</th>
                <th class="num">QSOs</th>
                <th>First worked</th>
              </tr>
            </thead>
            <tbody>
              {#each items as i (i.key)}
                <tr class={i.confirmed ? "tint-confirmed" : i.worked ? "" : "missing"} class:linkable={canShowInLog && i.worked} onclick={() => canShowInLog && i.worked && inLog(i)} title={canShowInLog && i.worked ? "Show these QSOs in the log" : undefined}>
                  <td>{i.label}{#if i.label !== i.key && detail.award === "dxcc"}<span class="key muted mono small">{i.key}</span>{/if}</td>
                  <td class="status-cell">{i.confirmed ? "✓ Confirmed" : i.worked ? "Worked" : "—"}</td>
                  {#each bandCols as b (b)}
                    {@const st = bandState(i, b)}
                    <td class="slot {st}" title="{b}: {st === 'c' ? 'confirmed' : st === 'w' ? 'worked' : 'not worked'}">{st === "c" ? "C" : st === "w" ? "W" : ""}</td>
                  {/each}
                  {#each ["CW", "phone", "digital"] as g (g)}
                    {@const st = i.modes_confirmed.includes(g) ? "c" : i.modes.includes(g) ? "w" : ""}
                    <td class="slot {st}">{st === "c" ? "C" : st === "w" ? "W" : ""}</td>
                  {/each}
                  <td class="num">{i.qsos || ""}</td>
                  <td class="mono">{i.first ?? ""}</td>
                </tr>
              {:else}
                <tr><td class="empty" colspan={bandCols.length + 7}>Nothing to show.</td></tr>
              {/each}
            </tbody>
          </table>
        </div>
        <p class="muted small">C confirmed, W worked. {canShowInLog ? "Click a worked one to see its QSOs in the log." : ""}</p>
        {#if detail.award === "iota"}<IotaFinder />{/if}
      {/if}
    </div>
  {:else if awards}
    <!-- Every award -->
    <div class="award-cards">
      {#each awards as a (a.award)}
        {@const r = ring(a)}
        <button class="award-card" onclick={() => ((open = a.award), (show = "all"), (find = ""))} aria-label="{a.name}: {a.confirmed} confirmed, {a.worked} worked. Open">
          <svg class="award-ring" viewBox="0 0 100 100" aria-hidden="true">
            <circle cx="50" cy="50" r="40" class="ring-track" />
            <circle cx="50" cy="50" r="40" class="ring-worked" stroke-dasharray="{r.worked.len} {r.worked.c}" />
            <circle cx="50" cy="50" r="30" class="ring-track" />
            <circle cx="50" cy="50" r="30" class="ring-confirmed" stroke-dasharray="{r.confirmed.len} {r.confirmed.c}" />
            <text x="50" y="55" text-anchor="middle" class="ring-num">{a.target ? `${Math.round((a.confirmed / a.target) * 100)}%` : fmt(a.confirmed)}</text>
          </svg>
          <div class="award-text">
            <div class="award-name">{a.name}{#if a.target && a.confirmed >= a.target} <span class="done-badge">★ Complete</span>{/if}</div>
            <div class="muted small">{BLURB[a.award]}</div>
            <div class="award-nums">
              <span><strong>{fmt(a.confirmed)}</strong> confirmed</span>
              <span><strong>{fmt(a.worked)}</strong> worked{a.target ? ` of ${fmt(a.target)}` : ""}</span>
            </div>
            {#if a.next_milestone}
              <div class="small">
                <span class="next">{fmt(a.next_milestone - a.confirmed)} to go</span> for {fmt(a.next_milestone)}
                {#if a.worked - a.confirmed > 0}<span class="muted"> · {fmt(a.worked - a.confirmed)} worked, awaiting confirmation</span>{/if}
              </div>
            {/if}
            {#if a.latest.length > 0}
              <div class="latest muted small">Latest: {a.latest.slice(0, 3).map((n) => `${n.label} (${n.date})`).join(", ")}</div>
            {/if}
          </div>
        </button>
      {/each}
    </div>
    <p class="muted note">
      Counted from your log, with the confirmations ticked above (for the whole program, as in the Log). This is your
      own progress: award sponsors have their own rules about which confirmations they credit.
      <button class="link help-link" onclick={() => app.openHelp("16-awards-and-lotw")}>More about awards</button>
    </p>
  {:else if !problem}
    <p class="muted">Loading…</p>
  {/if}
</section>
