<!--
  One QSO's confirmations, service by service: what was sent and what came back, with dates
  and how cards travel. Each click changes the QSO at once (through `onchange`, which can be
  undone).
-->
<script lang="ts">
  import { qslChange, qslMark, utcDate, type Qso } from "@shacksuite/ui";

  let {
    qso,
    onchange,
    busy = false,
  }: {
    qso: Qso;
    onchange: (changes: Record<string, string | null>, what: string) => void;
    busy?: boolean;
  } = $props();

  type Editable = "lotw" | "card" | "eqsl";
  interface Choice {
    letter: string | null;
    label: string;
    title: string;
  }

  const SENT: Record<Editable, Choice[]> = {
    lotw: [
      { letter: null, label: "No", title: "Not uploaded to LoTW" },
      { letter: "Y", label: "Uploaded", title: "Uploaded to LoTW" },
    ],
    card: [
      { letter: null, label: "No", title: "No card sent" },
      { letter: "Q", label: "Queued", title: "A card is queued to go out" },
      { letter: "R", label: "Wanted", title: "The other station asked for your card" },
      { letter: "Y", label: "Sent", title: "A card was sent" },
    ],
    eqsl: [
      { letter: null, label: "No", title: "Not sent to eQSL" },
      { letter: "Y", label: "Sent", title: "Sent to eQSL" },
    ],
  };
  const RCVD: Record<Editable, Choice[]> = {
    lotw: [
      { letter: null, label: "No", title: "Not confirmed on LoTW" },
      { letter: "Y", label: "Yes", title: "Confirmed on LoTW" },
      { letter: "V", label: "Credited", title: "Confirmed, and award credit granted" },
    ],
    card: [
      { letter: null, label: "No", title: "No card back" },
      { letter: "R", label: "Asked", title: "You asked for a card and are waiting" },
      { letter: "Y", label: "Yes", title: "The card arrived" },
      { letter: "V", label: "Credited", title: "Card checked and award credit granted" },
    ],
    eqsl: [
      { letter: null, label: "No", title: "No eQSL back" },
      { letter: "Y", label: "Yes", title: "An eQSL arrived" },
    ],
  };
  const NAMES: Record<Editable, string> = { lotw: "LoTW", card: "Card", eqsl: "eQSL" };

  /** ADIF's other letters, for a status brought in from another program that the usual
   *  choices for that service don't offer. */
  const OTHER: Record<string, Omit<Choice, "letter">> = {
    R: { label: "Requested", title: "Marked requested (R) in the log" },
    Q: { label: "Queued", title: "Marked queued (Q) in the log" },
    I: { label: "Ignore", title: "Marked ignore (I): not to be sent or chased" },
    V: { label: "Credited", title: "Confirmed, and award credit granted (V)" },
    Y: { label: "Yes", title: "Marked yes (Y)" },
  };

  /** The choices for one side of a service, with the QSO's own letter added if it is one
   *  the usual choices don't have, so what the log says is always shown. */
  function choices(s: Editable, side: "sent" | "rcvd"): Choice[] {
    const base = side === "sent" ? SENT[s] : RCVD[s];
    const now = letter(s, side);
    if (now === null || base.some((c) => c.letter === now)) return base;
    const other = OTHER[now] ?? { label: now, title: `Marked ${now} in the log` };
    return [...base, { letter: now, ...other }];
  }
  const VIA = [
    { value: "", label: "—" },
    { value: "B", label: "Bureau" },
    { value: "D", label: "Direct" },
    { value: "E", label: "Electronic" },
    { value: "M", label: "Manager" },
  ];

  function letter(s: Editable, side: "sent" | "rcvd"): string | null {
    const v =
      s === "card"
        ? side === "sent" ? qso.qsl_sent : qso.qsl_rcvd
        : s === "lotw"
          ? side === "sent" ? qso.lotw_qsl_sent : qso.lotw_qsl_rcvd
          : side === "sent" ? qso.eqsl_qsl_sent : qso.eqsl_qsl_rcvd;
    return v && v !== "N" ? v : null;
  }

  function date(s: Editable, side: "sent" | "rcvd"): string | null | undefined {
    if (s === "card") return side === "sent" ? qso.qsl_sent_date : qso.qsl_rcvd_date;
    if (s === "lotw") return side === "sent" ? qso.lotw_sent_date : qso.lotw_rcvd_date;
    return side === "sent" ? qso.eqsl_sent_date : qso.eqsl_rcvd_date;
  }

  function set(s: Editable, side: "sent" | "rcvd", c: Choice) {
    if (letter(s, side) === c.letter) return;
    // A card marked sent or received direct keeps its route; a new one starts as the bureau.
    const via = s === "card" && c.letter === "Y" ? (side === "sent" ? qso.qsl_sent_via : qso.qsl_rcvd_via) ?? "B" : undefined;
    onchange(qslChange(s, side, c.letter, utcDate(), via), `${NAMES[s]} ${side === "sent" ? "sent" : "received"}: ${c.label}`);
  }

  function setVia(side: "sent" | "rcvd", value: string) {
    onchange({ [`qsl_${side}_via`]: value || null }, `Card ${side === "sent" ? "sent" : "received"} via ${value || "—"}`);
  }

  let manager = $state("");
  $effect(() => {
    manager = qso.qsl_via ?? "";
  });
  function saveManager() {
    const v = manager.trim();
    if (v === (qso.qsl_via ?? "")) return;
    onchange({ qsl_via: v || null }, v ? `QSL via ${v}` : "QSL route cleared");
  }

  const qrz = $derived(qslMark(qso, "qrz"));
  const clublog = $derived(qslMark(qso, "clublog"));
</script>

<div class="qsl-matrix" aria-busy={busy}>
  {#each ["lotw", "card", "eqsl"] as const as s, n (s)}
    {#if n > 0}<div class="qsl-rule"></div>{/if}
    {#each ["sent", "rcvd"] as const as side, k (side)}
      <div class="qsl-service">{k === 0 ? NAMES[s] : ""}</div>
      <div class="qsl-side">{side === "sent" ? "Sent" : "Received"}</div>
      <div class="segmented small" role="group" aria-label="{NAMES[s]} {side === 'sent' ? 'sent' : 'received'}">
        {#each choices(s, side) as c (c.label)}
          <button type="button" aria-pressed={letter(s, side) === c.letter} title={c.title} disabled={busy} onclick={() => set(s, side, c)}>{c.label}</button>
        {/each}
      </div>
      <span class="qsl-date mono">
        {date(s, side) ?? ""}
        {#if s === "card" && letter(s, side)}
          <select
            class="via"
            aria-label="How the card {side === 'sent' ? 'went' : 'came'}"
            value={(side === "sent" ? qso.qsl_sent_via : qso.qsl_rcvd_via) ?? ""}
            disabled={busy}
            onchange={(e) => setVia(side, e.currentTarget.value)}
          >
            {#each VIA as v (v.value)}<option value={v.value}>{v.label}</option>{/each}
          </select>
        {/if}
      </span>
    {/each}
  {/each}
  <div class="qsl-rule"></div>
  <div class="qsl-service">QRZ</div>
  <div class="qsl-side">{qrz === "none" ? "Not uploaded" : "Uploaded"}</div>
  <div class:ok-text={qrz === "rcvd"}>{qrz === "rcvd" ? "✓ Confirmed" : "Not confirmed"}</div>
  <span></span>
  <div class="qsl-rule"></div>
  <div class="qsl-service">Club Log</div>
  <div class="qsl-side">{clublog === "none" ? "Not uploaded" : "Uploaded"}</div>
  <div class:ok-text={clublog === "rcvd"}>{clublog === "rcvd" ? "✓ Matched" : "Not matched"}</div>
  <span></span>
</div>
<label class="qsl-manager">
  <span>QSL via</span>
  <input
    bind:value={manager}
    onblur={saveManager}
    onkeydown={(e) => e.key === "Enter" && saveManager()}
    placeholder="Manager or route, e.g. M0OXO, direct only"
    autocomplete="off"
    disabled={busy}
  />
</label>
