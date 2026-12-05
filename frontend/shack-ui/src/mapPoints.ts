// Turns the things a map can show (cluster spots, stations heard by WSJT-X, stations in the
// log) into one kind of point, so a map draws them all the same way.

import { suspectText } from "./spots";
import type { Heard, LoggedStation, PskReport, Spot, SpotStatus, Tier, WsjtxDecode } from "./api";
import { TIER_LABEL, needTag, tierFromStatus } from "./needs";

/** Where a point came from. */
export type MapSource = "cluster" | "wsjtx" | "log" | "pskreporter";

/** What a point's colour means. */
export type MapTone =
  /** A new entity, band or mode: worth stopping for. */
  | "needed"
  /** A new callsign in an entity already worked. */
  | "new_call"
  /** Already worked (or status unknown). */
  | "worked"
  /** In the log and confirmed. */
  | "confirmed"
  /** In the log, not yet confirmed. */
  | "logged"
  /** A station that reported hearing this one, to PSK Reporter. */
  | "report";

export interface MapPoint {
  /** Unique among all points on the map. */
  key: string;
  source: MapSource;
  call: string;
  lat: number;
  lon: number;
  /** True when placed by DXCC entity rather than locator: only roughly right. */
  approximate: boolean;
  tone: MapTone;
  /** For a spot or a station heard: what it would add, which sets its colour as in the lists. */
  tier?: Tier;
  /** 0 is the most interesting; such points are drawn on top and always labelled. */
  rank: number;
  /** One line about the point, for when the pointer is over it. */
  detail: string;
}

export function toneOf(status: SpotStatus | null | undefined): MapTone {
  switch (status) {
    case "atno":
    case "new_band":
    case "new_mode":
      return "needed";
    case "new_call":
      return "new_call";
    default:
      return "worked";
  }
}

/** How prominent a tier's mark is: 0 for a new country, down to 3 for one already worked. */
export function tierRankOf(tier: Tier): number {
  switch (tier) {
    case "dxcc":
      return 0;
    case "dxcc_unconfirmed":
    case "slot":
      return 1;
    case "award":
    case "new_call":
      return 2;
    default:
      return 3;
  }
}

/** A tier and its tags in words, for the readout. */
function tierWords(tier: Tier, needs: readonly { award: string }[] | undefined): string {
  const tags = (needs ?? []).map((n) => needTag(n as Parameters<typeof needTag>[0]));
  return [TIER_LABEL[tier], ...tags].join(", ");
}

export function rankOf(status: SpotStatus | null | undefined): number {
  switch (status) {
    case "atno":
      return 0;
    case "new_band":
    case "new_mode":
      return 1;
    case "new_call":
      return 2;
    default:
      return 3;
  }
}

const join = (parts: (string | null | undefined | false)[]) => parts.filter(Boolean).join(" · ");

/** A cluster spot, or null if nothing says where the station is. */
export function spotPoint(spot: Spot): MapPoint | null {
  const p = spot.position;
  if (!p) return null;
  const freq = `${(spot.freq_khz / 1000).toFixed(3)} MHz`;
  return {
    key: `cluster:${spot.id}`,
    source: "cluster",
    call: spot.dx_call,
    lat: p.lat,
    lon: p.lon,
    approximate: p.source === "dxcc",
    tone: toneOf(spot.status),
    tier: spot.tier ?? tierFromStatus(spot.status),
    rank: tierRankOf(spot.tier ?? tierFromStatus(spot.status)),
    detail: join([
      [freq, spot.mode].filter(Boolean).join(" "),
      tierWords(spot.tier ?? tierFromStatus(spot.status), spot.needs),
      spot.country,
      p.source === "callbook" ? "at its QRZ locator" : undefined,
      spot.suspect ? `possibly misread: ${suspectText(spot.suspect)}` : undefined,
      spot.spotter && `spotted by ${spot.spotter} at ${spot.spot_time.slice(11, 16)}Z`,
    ]),
  };
}

/** The latest a map knows of a station WSJT-X has heard. */
export interface HeardEntry {
  heard: Heard;
  /** The last message from it. */
  message: string;
  snr: number;
  /** When it was last heard (the computer's clock). */
  at: number;
}

/** Records a decode's sender in a map of stations by callsign. Returns whether it changed. */
export function rememberHeard(
  stations: Map<string, HeardEntry>,
  decode: WsjtxDecode,
  at: number = Date.now(),
): boolean {
  const heard = decode.heard;
  if (!heard || decode.off_air) return false;
  stations.set(heard.call, { heard, message: decode.message, snr: decode.snr, at });
  return true;
}

/** A station WSJT-X heard, or null if nothing says where it is. */
export function heardPoint(entry: HeardEntry): MapPoint | null {
  const { heard } = entry;
  const p = heard.position;
  if (!p) return null;
  return {
    key: `wsjtx:${heard.call}`,
    source: "wsjtx",
    call: heard.call,
    lat: p.lat,
    lon: p.lon,
    approximate: p.source === "dxcc",
    tone: toneOf(heard.status),
    tier: heard.tier ?? tierFromStatus(heard.status),
    rank: tierRankOf(heard.tier ?? tierFromStatus(heard.status)),
    detail: join([
      `“${entry.message}”`,
      `${entry.snr > 0 ? "+" : ""}${entry.snr} dB`,
      tierWords(heard.tier ?? tierFromStatus(heard.status), heard.needs),
      heard.grid ?? (p.source === "callbook" ? "at its QRZ locator" : undefined),
      heard.country,
    ]),
  };
}

/** A station in the log, or null if nothing says where it is. */
export function loggedPoint(station: LoggedStation): MapPoint | null {
  const p = station.position;
  if (!p) return null;
  return {
    key: `log:${station.callsign}`,
    source: "log",
    call: station.callsign,
    lat: p.lat,
    lon: p.lon,
    approximate: p.source === "dxcc",
    tone: station.confirmed ? "confirmed" : "logged",
    rank: 3,
    detail: join([
      `${station.qsos} QSO${station.qsos === 1 ? "" : "s"}`,
      station.bands.length > 0 && [...station.bands].sort(byBand).join(" "),
      `last ${station.last_date}`,
      station.confirmed ? "confirmed" : "not confirmed",
      station.country,
    ]),
  };
}

/** Orders band names from long wavelength to short (160m before 20m before 70cm). */
export function byBand(a: string, b: string): number {
  const metres = (band: string) => {
    const m = /^([\d.]+)(mm|cm|m)$/i.exec(band.trim());
    if (!m) return 0;
    const n = Number(m[1]);
    const unit = m[2]!.toLowerCase();
    return unit === "m" ? n : unit === "cm" ? n / 100 : n / 1000;
  };
  return metres(b) - metres(a);
}

/** Which PSK Reporter reports a map shows. */
export interface PskFilter {
  /** Only this band, or every band when empty. */
  band?: string;
  /** Only reports at or after this time, seconds since 1970. */
  since?: number;
}

/** How strongly a signal was heard, as a rank: stronger is bigger on the map. */
export function snrRank(snr: number | null | undefined): number {
  if (snr === null || snr === undefined) return 3;
  return snr >= 0 ? 1 : snr >= -12 ? 2 : 3;
}

/**
 * One point for each station that reported hearing this one, at its latest report, newest
 * first. The reports may come in any order. The detail lists every band it heard on.
 */
export function pskPoints(reports: readonly PskReport[], filter: PskFilter = {}): MapPoint[] {
  const latest = new Map<string, { report: PskReport; bands: Set<string> }>();
  for (const r of reports) {
    if (filter.band && r.band !== filter.band) continue;
    if (filter.since !== undefined && r.unix < filter.since) continue;
    const entry = latest.get(r.receiver);
    if (!entry) {
      latest.set(r.receiver, { report: r, bands: new Set(r.band ? [r.band] : []) });
      continue;
    }
    if (r.band) entry.bands.add(r.band);
    if (r.unix > entry.report.unix) entry.report = r;
  }
  const points: MapPoint[] = [];
  const newestFirst = [...latest.values()].sort((a, b) => b.report.unix - a.report.unix);
  for (const { report: r, bands } of newestFirst) {
    const p = r.position;
    if (!p) continue;
    const snr = r.snr === null || r.snr === undefined ? null : `${r.snr > 0 ? "+" : ""}${r.snr} dB`;
    points.push({
      key: `pskreporter:${r.receiver}`,
      source: "pskreporter",
      call: r.receiver,
      lat: p.lat,
      lon: p.lon,
      approximate: p.source === "dxcc",
      tone: "report",
      rank: snrRank(r.snr),
      detail: join([
        `heard you on ${[r.band, r.mode].filter(Boolean).join(" ") || "an unknown band"}`,
        snr,
        `at ${r.time.slice(11, 16)}Z`,
        bands.size > 1 && `also on ${[...bands].filter((b) => b !== r.band).sort(byBand).join(" ")}`,
        r.receiver_grid ?? undefined,
        r.country,
      ]),
    });
  }
  return points;
}

/** Number of distinct points `pskPoints` would give if every receiver could be placed. */
export function pskReceiverCount(reports: readonly PskReport[], filter: PskFilter = {}): number {
  const seen = new Set<string>();
  for (const r of reports) {
    if (filter.band && r.band !== filter.band) continue;
    if (filter.since !== undefined && r.unix < filter.since) continue;
    seen.add(r.receiver);
  }
  return seen.size;
}
