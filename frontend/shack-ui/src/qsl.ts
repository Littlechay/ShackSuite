import type { Qso, QslCondition, QslService, QslState } from "./api";

/** The confirmation services, in the order the log shows them. */
export const QSL_SERVICES: readonly QslService[] = ["lotw", "card", "eqsl", "qrz", "clublog"];

/** How each service is named, in full and as a badge of a letter or two. */
export const QSL_SERVICE_LABEL: Record<QslService, string> = {
  lotw: "LoTW",
  card: "QSL card",
  eqsl: "eQSL",
  qrz: "QRZ",
  clublog: "Club Log",
};
export const QSL_SERVICE_LETTER: Record<QslService, string> = {
  lotw: "L",
  card: "C",
  eqsl: "E",
  qrz: "Q",
  clublog: "CL",
};

/** Where a QSO stands with one service, most advanced last. */
export type QslMark = "none" | "to_send" | "sent" | "requested" | "rcvd" | "verified";

export const QSL_MARK_LABEL: Record<QslMark, string> = {
  none: "not sent",
  to_send: "to send",
  sent: "sent",
  requested: "requested",
  rcvd: "confirmed",
  verified: "credit granted",
};

export interface QslBadge {
  service: QslService;
  mark: QslMark;
  /** A sentence for a tooltip: "LoTW: confirmed 2026-12-07". */
  title: string;
}

const VIA: Record<string, string> = { B: "bureau", D: "direct", E: "electronic", M: "manager" };

function extra(q: Qso, name: string): string | undefined {
  const fields = q.extra_fields as Record<string, string> | null | undefined;
  return fields?.[name]?.trim() || undefined;
}

/** The sent and received status letters and dates of a QSO for one service. */
function letters(q: Qso, s: QslService) {
  switch (s) {
    case "card":
      return { sent: q.qsl_sent, rcvd: q.qsl_rcvd, sentDate: q.qsl_sent_date, rcvdDate: q.qsl_rcvd_date };
    case "lotw":
      return { sent: q.lotw_qsl_sent, rcvd: q.lotw_qsl_rcvd, sentDate: q.lotw_sent_date, rcvdDate: q.lotw_rcvd_date };
    case "eqsl":
      return { sent: q.eqsl_qsl_sent, rcvd: q.eqsl_qsl_rcvd, sentDate: q.eqsl_sent_date, rcvdDate: q.eqsl_rcvd_date };
    case "qrz": {
      const up = q.qrz_upload_status;
      return {
        sent: up === "Y" || up === "M" ? "Y" : null,
        rcvd: extra(q, "APP_QRZLOG_STATUS") === "C" ? "Y" : null,
        sentDate: q.qrz_upload_date,
        rcvdDate: extra(q, "APP_QRZLOG_QSLDATE"),
      };
    }
    case "clublog": {
      const up = q.clublog_upload_status;
      return {
        sent: up === "Y" || up === "M" ? "Y" : null,
        rcvd: extra(q, "APP_CLUBLOG_MATCH") === "Y" ? "Y" : null,
        sentDate: q.clublog_upload_date,
        rcvdDate: extra(q, "APP_CLUBLOG_MATCH_DATE"),
      };
    }
  }
}

/** Where a QSO stands with a service. */
export function qslMark(q: Qso, s: QslService): QslMark {
  const { sent, rcvd } = letters(q, s);
  if (rcvd === "V") return "verified";
  if (rcvd === "Y") return "rcvd";
  if (rcvd === "R") return "requested";
  if (sent === "Y") return "sent";
  if (sent === "R" || sent === "Q") return "to_send";
  return "none";
}

/** One badge per service, for the log's QSL column. */
export function qslBadges(q: Qso): QslBadge[] {
  return QSL_SERVICES.map((service) => {
    const mark = qslMark(q, service);
    const { sentDate, rcvdDate } = letters(q, service);
    const via = service === "card" ? VIA[(mark === "rcvd" ? q.qsl_rcvd_via : q.qsl_sent_via) ?? ""] : undefined;
    const date = mark === "rcvd" || mark === "verified" ? rcvdDate : mark === "sent" ? sentDate : undefined;
    const title = [
      `${QSL_SERVICE_LABEL[service]}: ${QSL_MARK_LABEL[mark]}`,
      date ? ` ${date}` : "",
      via ? ` (${via})` : "",
    ].join("");
    return { service, mark, title };
  });
}

/** The services that have confirmed a QSO. */
export function qslConfirmedBy(q: Qso): QslService[] {
  return QSL_SERVICES.filter((s) => {
    const m = qslMark(q, s);
    return m === "rcvd" || m === "verified";
  });
}

/** Whether a QSO is confirmed by any of these sources. */
export function isConfirmed(q: Qso, sources: readonly QslService[]): boolean {
  return qslConfirmedBy(q).some((s) => sources.includes(s));
}

/** Whether award credit has been granted for the QSO (a `V`, or LoTW's `CREDIT_GRANTED`). */
export function isVerified(q: Qso): boolean {
  return QSL_SERVICES.some((s) => qslMark(q, s) === "verified") || extra(q, "CREDIT_GRANTED") !== undefined;
}

/** How a row of the log is tinted. */
export type RowTint = "verified" | "confirmed" | "awaiting" | "none";

/** Verified beats confirmed (by a counted source) beats awaiting a reply. */
export function rowTint(q: Qso, sources: readonly QslService[]): RowTint {
  if (isConfirmed(q, sources)) return isVerified(q) ? "verified" : "confirmed";
  const waiting = QSL_SERVICES.some((s) => {
    const m = qslMark(q, s);
    return m === "requested" || (s === "card" && m === "sent");
  });
  return waiting ? "awaiting" : "none";
}

/** The change that sets one service's sent or received status, with today's date. */
export function qslChange(
  service: Exclude<QslService, "qrz" | "clublog">,
  side: "sent" | "rcvd",
  letter: string | null,
  today: string,
  via?: string | null,
): Record<string, string | null> {
  const status = { card: `qsl_${side}`, lotw: `lotw_qsl_${side}`, eqsl: `eqsl_qsl_${side}` }[service];
  const date = { card: `qsl_${side}_date`, lotw: `lotw_${side}_date`, eqsl: `eqsl_${side}_date` }[service];
  const dated = letter === "Y" || letter === "V";
  const out: Record<string, string | null> = { [status]: letter, [date]: dated ? today : null };
  if (service === "card" && via !== undefined) out[`qsl_${side}_via`] = via;
  return out;
}

/** What the log's search box understood. */
export interface ParsedSearch {
  call?: string;
  bands: string[];
  modes: string[];
  country?: string;
  from?: string;
  to?: string;
  qsl: QslCondition[];
  text?: string;
  /** Tokens it couldn't use, to point out. */
  unknown: string[];
}

const SERVICES: Record<string, QslService> = {
  lotw: "lotw",
  card: "card",
  qsl: "card",
  eqsl: "eqsl",
  qrz: "qrz",
  clublog: "clublog",
  cl: "clublog",
};
const STATES: Record<string, QslState> = {
  rcvd: "rcvd",
  received: "rcvd",
  confirmed: "rcvd",
  yes: "rcvd",
  sent: "sent",
  uploaded: "sent",
  not_sent: "not_sent",
  unsent: "not_sent",
  to_send: "to_send",
  queued: "to_send",
  requested: "requested",
  not_rcvd: "not_rcvd",
  not_asked: "not_asked",
  unasked: "not_asked",
  no: "not_rcvd",
};

/**
 * Reads the log's search box. Plain words search names, QTHs, comments and references; a
 * word that looks like a callsign (or has `*`) matches callsigns; and `key:value` tokens
 * filter: `band:20m,40m`, `mode:cw`, `country:japan`, `from:2026-01-01`, `to:...`,
 * `lotw:rcvd`, `card:to_send` and so on, with `!lotw` for "not confirmed on LoTW".
 */
export function parseLogSearch(input: string): ParsedSearch {
  const out: ParsedSearch = { bands: [], modes: [], qsl: [], unknown: [] };
  const words: string[] = [];
  for (const raw of input.trim().split(/\s+/).filter(Boolean)) {
    const token = raw.toLowerCase();
    const negated = token.startsWith("!") ? SERVICES[token.slice(1)] : undefined;
    if (negated) {
      out.qsl.push(`${negated}:not_rcvd`);
      continue;
    }
    const colon = token.indexOf(":");
    if (colon > 0) {
      const key = token.slice(0, colon);
      const value = raw.slice(colon + 1);
      const list = value.split(",").map((v) => v.trim()).filter(Boolean);
      if (key === "band" || key === "b") out.bands.push(...list.map((b) => b.toLowerCase()));
      else if (key === "mode" || key === "m") out.modes.push(...list.map((m) => m.toUpperCase()));
      else if (key === "country" || key === "dx") out.country = value.replace(/_/g, " ");
      else if (key === "call") out.call = value.toUpperCase();
      else if (key === "from" && /^\d{4}-\d{2}-\d{2}$/.test(value)) out.from = value;
      else if (key === "to" && /^\d{4}-\d{2}-\d{2}$/.test(value)) out.to = value;
      else {
        const s = SERVICES[key];
        const st = STATES[value.toLowerCase()];
        if (s && st && !((s === "qrz" || s === "clublog") && (st === "to_send" || st === "requested")))
          out.qsl.push(`${s}:${st}`);
        else out.unknown.push(raw);
      }
      continue;
    }
    words.push(raw);
  }
  const callish = (w: string) => /[*?]/.test(w) || (/^[a-z0-9/]{3,}$/i.test(w) && /\d/.test(w) && /[a-z]/i.test(w));
  const only = words.length === 1 ? words[0] : undefined;
  if (only !== undefined && callish(only)) out.call = only.toUpperCase();
  else if (words.length) out.text = words.join(" ");
  return out;
}
