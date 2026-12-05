import { describe, expect, it } from "vitest";
import type { LoggedStation, PskReport, Spot, WsjtxDecode } from "./api";
import {
  byBand,
  heardPoint,
  loggedPoint,
  pskPoints,
  pskReceiverCount,
  rememberHeard,
  snrRank,
  spotPoint,
  toneOf,
  type HeardEntry,
} from "./mapPoints";

const spot = (over: Partial<Spot> = {}): Spot => ({
  id: 7,
  source: "cluster",
  spotter: "W3LPL",
  dx_call: "VP8LP",
  freq_khz: 14074,
  band: "20m",
  mode: "FT8",
  spot_time: "2026-12-04T01:23:00Z",
  received_at: "2026-12-04T01:23:05Z",
  status: "atno",
  worked: { before: false, on_band: false, on_band_mode: false },
  country: "Falkland Islands",
  position: { lat: -51.5, lon: -57, source: "grid" },
  ...over,
});

const decode = (over: Partial<WsjtxDecode> = {}): WsjtxDecode => ({
  id: "WSJT-X",
  new: true,
  time: "01:23:15",
  snr: -12,
  dt: 0.2,
  df: 1234,
  mode: "~",
  message: "K1ABC W9XYZ -07",
  low_confidence: false,
  off_air: false,
  heard: {
    call: "W9XYZ",
    grid: "EN37",
    status: "new_call",
    country: "United States",
    position: { lat: 37.5, lon: -89, source: "grid" },
  },
  ...over,
});

describe("map points", () => {
  it("place a spot and describe it", () => {
    const p = spotPoint(spot())!;
    expect(p).toMatchObject({ key: "cluster:7", call: "VP8LP", lat: -51.5, lon: -57, approximate: false });
    expect(p.tone).toBe("needed");
    expect(p.rank).toBe(0);
    // Without a tier from the server, it is worked out from the status.
    expect(p.tier).toBe("dxcc");
    expect(p.detail).toBe("14.074 MHz FT8 · New country · Falkland Islands · spotted by W3LPL at 01:23Z");
    const tagged = spotPoint({
      ...spot(),
      tier: "award",
      needs: [{ award: "grid", kind: "new", value: "FD54" }],
    } as Spot)!;
    expect(tagged.tier).toBe("award");
    expect(tagged.rank).toBe(2);
    expect(tagged.detail).toContain("New for an award, FD54");
    expect(spotPoint(spot({ position: { lat: 1, lon: 2, source: "dxcc" } }))!.approximate).toBe(true);
    expect(spotPoint(spot({ position: null }))).toBeNull();
    // Placed by its callbook locator: exact enough, and said so.
    const home = spotPoint(spot({ position: { lat: 1, lon: 2, source: "callbook" } }))!;
    expect(home.approximate).toBe(false);
    expect(home.detail).toContain("at its QRZ locator");
    expect(spotPoint(spot({ suspect: "one_skimmer" }))!.detail).toContain(
      "possibly misread: only one skimmer has heard it",
    );
  });

  it("colour by how much the station is needed", () => {
    expect(["atno", "new_band", "new_mode"].map((s) => toneOf(s as Spot["status"]))).toEqual([
      "needed",
      "needed",
      "needed",
    ]);
    expect(toneOf("new_call")).toBe("new_call");
    expect(toneOf("confirmed")).toBe("worked");
    expect(toneOf(null)).toBe("worked");
  });

  it("keep the latest decode of each station heard", () => {
    const stations = new Map<string, HeardEntry>();
    expect(rememberHeard(stations, decode(), 1000)).toBe(true);
    expect(rememberHeard(stations, decode({ message: "K1ABC W9XYZ RR73", snr: 3 }), 2000)).toBe(true);
    expect(rememberHeard(stations, decode({ heard: null, message: "TNX BOB 73 GL" }))).toBe(false);
    expect(rememberHeard(stations, decode({ off_air: true }))).toBe(false);
    expect(stations.size).toBe(1);
    const p = heardPoint(stations.get("W9XYZ")!)!;
    expect(p.key).toBe("wsjtx:W9XYZ");
    expect(p.tone).toBe("new_call");
    expect(p.detail).toBe("“K1ABC W9XYZ RR73” · +3 dB · New call · EN37 · United States");
  });

  it("place logged stations, coloured by confirmation", () => {
    const station: LoggedStation = {
      callsign: "G4ABC",
      qsos: 3,
      bands: ["20m", "160m", "70cm", "40m"],
      last_date: "2026-11-30",
      confirmed: true,
      grid: "IO91",
      country: "England",
      position: { lat: 51.5, lon: -1, source: "grid" },
    };
    const p = loggedPoint(station)!;
    expect(p.tone).toBe("confirmed");
    expect(p.detail).toBe("3 QSOs · 160m 40m 20m 70cm · last 2026-11-30 · confirmed · England");
    expect(loggedPoint({ ...station, confirmed: false })!.tone).toBe("logged");
    expect(loggedPoint({ ...station, position: null })).toBeNull();
  });

  it("order bands by wavelength", () => {
    expect(["6m", "2mm", "160m", "23cm", "17m"].sort(byBand)).toEqual(["160m", "17m", "6m", "23cm", "2mm"]);
  });
});

describe("PSK Reporter points", () => {
  const report = (receiver: string, band: string, snr: number | null, unix: number, grid: string | null = "FN42"): PskReport => ({
    sequence: unix,
    time: new Date(unix * 1000).toISOString().replace(/\.\d+Z$/, "Z"),
    unix,
    frequency_hz: 14_075_000,
    band,
    mode: "FT8",
    snr,
    sender: "ZL2CH",
    sender_grid: "RE68",
    receiver,
    receiver_grid: grid,
    receiver_dxcc: 291,
    country: "United States",
    position: grid ? { lat: 42.5, lon: -71, source: "grid" } : null,
  });
  // Newest first, as the server sends them.
  const reports = [
    report("K1ABC", "20m", -8, 1_800_000_300),
    report("VK2XYZ", "40m", 4, 1_800_000_200),
    report("K1ABC", "40m", -15, 1_800_000_100),
    report("JA1NOWHERE", "20m", -20, 1_800_000_050, null),
  ];

  it("gives one point per receiver, at its latest report", () => {
    const points = pskPoints(reports);
    expect(points.map((p) => p.call)).toEqual(["K1ABC", "VK2XYZ"]);
    const k1 = points[0]!;
    expect(k1.source).toBe("pskreporter");
    expect(k1.tone).toBe("report");
    expect(k1.detail).toContain("heard you on 20m FT8");
    expect(k1.detail).toContain("-8 dB");
    expect(k1.detail).toContain("also on 40m");
    expect(points[1]!.detail).toContain("+4 dB");
  });

  it("filters by band and age, and counts receivers that can't be placed", () => {
    expect(pskPoints(reports, { band: "40m" }).map((p) => [p.call, p.detail.includes("-15 dB")])).toEqual([
      ["VK2XYZ", false],
      ["K1ABC", true],
    ]);
    expect(pskPoints(reports, { since: 1_800_000_250 }).map((p) => p.call)).toEqual(["K1ABC"]);
    expect(pskReceiverCount(reports)).toBe(3);
  });

  it("doesn't depend on the order reports arrive in", () => {
    const shuffled = [reports[2]!, reports[3]!, reports[0]!, reports[1]!];
    expect(pskPoints(shuffled).map((p) => [p.call, p.detail.includes("20m FT8")])).toEqual([
      ["K1ABC", true],
      ["VK2XYZ", false],
    ]);
  });

  it("makes stronger signals bigger", () => {
    expect([snrRank(5), snrRank(0), snrRank(-12), snrRank(-13), snrRank(null)]).toEqual([1, 1, 2, 3, 3]);
  });
});
