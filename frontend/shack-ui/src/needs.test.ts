import { describe, expect, it } from "vitest";
import {
  compareStations,
  holdOrder,
  qsoFilterActive,
  qsoQuery,
  shortCountry,
  decodeAge,
  needTag,
  needText,
  stationsFromDecodes,
  stationsFromSpots,
  tierClass,
  tierFromStatus,
  type Heard,
  type Need,
  type Spot,
  type WsjtxDecode,
} from "./index";

function decode(message: string, heard: Partial<Heard> | null, extra: Partial<WsjtxDecode> = {}): WsjtxDecode {
  return {
    id: "WSJT-X",
    new: true,
    time: "09:32:45",
    snr: -10,
    dt: 0.1,
    df: 1200,
    mode: "~",
    message,
    low_confidence: false,
    off_air: false,
    cq_call: null,
    status: null,
    country: null,
    heard: heard ? { call: "K1ABC", grid: null, position: null, status: "new_call", country: null, needs: [], tier: "new_call", ...heard } : null,
    to_me: false,
    ...extra,
  };
}

const now = new Date("2026-12-04T09:33:00Z");

describe("needs", () => {
  it("names needs briefly and in full", () => {
    const n = (award: Need["award"], kind: Need["kind"], value: string): Need => ({ award, kind, value });
    expect(needTag(n("dxcc", "new", "Japan"))).toBe("ATNO");
    expect(needTag(n("dxcc", "unconfirmed", "Japan"))).toBe("Unconfirmed");
    expect(needTag(n("dxcc", "new_band", "20m"))).toBe("New on 20m");
    expect(needTag(n("waz", "new", "25"))).toBe("WAZ 25");
    expect(needTag(n("grid", "new", "PM74"))).toBe("PM74");
    expect(needTag(n("pota", "new", "K-1234"))).toBe("POTA K-1234");
    expect(needText(n("dxcc", "unconfirmed", "Japan"))).toBe("Japan is worked but not confirmed");
    expect(needText(n("was", "new", "NV"))).toBe("New state NV");
  });

  it("falls back from statuses to tiers", () => {
    expect(tierFromStatus("atno")).toBe("dxcc");
    expect(tierFromStatus("new_mode")).toBe("slot");
    expect(tierFromStatus(null)).toBe("new_call");
    expect(tierClass("dxcc_unconfirmed")).toBe("tier-dxcc-unconfirmed");
  });

  it("measures decode ages across midnight", () => {
    expect(decodeAge("09:32:45", now)).toBe(15);
    expect(decodeAge("23:59:50", new Date("2026-12-05T00:00:05Z"))).toBe(15);
  });
});

describe("stationsFromDecodes", () => {
  it("keeps the latest decode of each station and says what it is doing", () => {
    const list = [
      decode("ZL1OSC K1ABC -05", { call: "K1ABC" }, { to_me: true, snr: -3 }),
      decode("CQ JA1XYZ PM95", { call: "JA1XYZ", tier: "dxcc", position: { lat: 35, lon: 139, source: "grid" } }, { cq_call: "JA1XYZ" }),
      decode("CQ K1ABC FN42", { call: "K1ABC" }, { cq_call: "K1ABC", time: "09:32:30" }),
      decode("VK2AB G4XYZ RR73", { call: "G4XYZ" }),
      decode("G4XYZ VK2AB -12", { call: "VK2AB" }),
      decode("K1ABC ZL1OSC RR73", { call: "ZL1OSC" }),
      decode("CQ OLD1 AA00", { call: "OLD1" }, { time: "09:20:00" }),
    ];
    const stations = stationsFromDecodes(list, { now, ownCall: "zl1osc", home: { lat: -41, lon: 173 } });
    expect(stations.map((s) => [s.call, s.activity, s.count])).toEqual([
      ["K1ABC", "calling_you", 2],
      ["JA1XYZ", "cq", 1],
      ["G4XYZ", "ending", 1],
      ["VK2AB", "busy", 1],
    ]);
    expect(stations[0]?.snr).toBe(-3);
    expect(stations[1]?.tier).toBe("dxcc");
    expect(stations[1]?.distanceKm).toBeGreaterThan(8000);
    expect(stations[0]?.distanceKm).toBeNull();
  });

  it("doesn't take a sign-off, a finished contact or an old call for a station calling", () => {
    const at = (time: string) => ({ to_me: true, time });
    const list = [
      decode("ZL1OSC K1ABC 73", { call: "K1ABC" }, at("09:32:45")),
      decode("ZL1OSC W9XYZ R-10", { call: "W9XYZ" }, at("09:32:45")),
      decode("ZL1OSC JA1XYZ PM95", { call: "JA1XYZ" }, at("09:30:00")),
      decode("ZL1OSC VK2AB QF56", { call: "VK2AB" }, at("09:32:45")),
    ];
    const stations = stationsFromDecodes(list, { now, callingSeconds: 60, finished: ["W9XYZ/P"], maxAgeSeconds: 600 });
    expect(stations.map((s) => [s.call, s.activity])).toEqual([
      ["K1ABC", "ending"],
      ["W9XYZ", "ending"],
      ["JA1XYZ", "called_you"],
      ["VK2AB", "calling_you"],
    ]);
  });
});

describe("stationsFromSpots", () => {
  it("keeps one entry per station and band", () => {
    const spot = (id: number, call: string, band: string, tier: Spot["tier"] = "new_call"): Spot => ({
      id,
      source: "cluster",
      spotter: "K1ABC",
      dx_call: call,
      freq_khz: band === "20m" ? 14074 : 7074,
      band,
      mode: "FT8",
      comment: null,
      spotter_grid: null,
      spot_time: "2026-12-03T01:23:00Z",
      received_at: "2026-12-03T01:23:04Z",
      worked: { before: false, on_band: false, on_band_mode: false },
      status: "new_call",
      needs: [],
      tier,
      country: null,
    });
    const s = stationsFromSpots([spot(3, "VP8LP", "20m", "dxcc"), spot(2, "VP8LP", "20m"), spot(1, "VP8LP", "40m")]);
    expect(s.map((x) => [x.key, x.count, x.spot.id, x.tier])).toEqual([
      ["VP8LP|20m", 2, 3, "dxcc"],
      ["VP8LP|40m", 1, 1, "new_call"],
    ]);
  });
});

describe("compareStations", () => {
  const st = (call: string, tier: Parameters<typeof tierClass>[0], snr: number, km: number | null, df = 1000) => ({
    call,
    tier,
    needs: [],
    snr,
    distanceKm: km,
    df,
  });
  const list = [st("A", "worked", 5, 100), st("B", "dxcc", -20, null, 500), st("C", "award", -5, 9000, 2000), st("D", "dxcc", -2, 18000)];
  const sorted = (by: Parameters<typeof compareStations>[0]) => [...list].sort((a, b) => compareStations(by, a, b)).map((s) => s.call);

  it("sorts by need, signal, distance and audio frequency", () => {
    expect(sorted("need")).toEqual(["D", "B", "C", "A"]);
    expect(sorted("signal")).toEqual(["A", "D", "C", "B"]);
    // Unknown distances go last.
    expect(sorted("distance")).toEqual(["D", "C", "A", "B"]);
    // A and D share 1000 Hz, so the more wanted comes first.
    expect(sorted("audio")).toEqual(["B", "D", "A", "C"]);
  });
});

describe("holdOrder", () => {
  it("keeps the old order and adds newcomers at the end", () => {
    const items = ["D", "A", "C", "E"].map((call) => ({ call }));
    expect(holdOrder(items, ["A", "B", "C", "D"], (i) => i.call).map((i) => i.call)).toEqual(["A", "C", "D", "E"]);
  });
});

describe("shortCountry", () => {
  it("shortens long official names and leaves the rest", () => {
    expect(shortCountry("Fed. Rep. of Germany")).toBe("Germany");
    expect(shortCountry("United States")).toBe("USA");
    expect(shortCountry("Japan")).toBe("Japan");
    expect(shortCountry(null)).toBe("");
  });
});

describe("qsoQuery", () => {
  it("builds the log filter query", () => {
    expect(qsoQuery({}, 50, 0)).toBe("?limit=50&offset=0");
    expect(qsoFilterActive({ call: " ", bands: [] })).toBe(false);
    expect(qsoQuery({ call: "vk*", bands: ["40m", "20m"], modes: ["FT8"], confirmed: false, text: " perth " }, 50, 100)).toBe(
      "?limit=50&offset=100&call=VK*&band=40m%2C20m&mode=FT8&confirmed=false&q=perth",
    );
    expect(qsoFilterActive({ confirmed: true })).toBe(true);
  });
});
