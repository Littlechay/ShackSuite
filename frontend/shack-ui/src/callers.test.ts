import { describe, expect, it } from "vitest";
import type { WsjtxDecode } from "./api";
import { expireCallers, isSignOff, noteCaller, sameStation } from "./callers";

const decode = (message: string, from: string, toMe: boolean, snr = -12): WsjtxDecode => ({
  id: "WS",
  new: true,
  time: "05:32:15",
  snr,
  dt: 0.2,
  df: 1500,
  mode: "~",
  message,
  low_confidence: false,
  off_air: false,
  cq_call: null,
  status: null,
  country: null,
  heard: { call: from, grid: "FN42", position: { lat: 42, lon: -71, source: "grid" }, status: "new_call", country: "United States" },
  to_me: toMe,
});

describe("callers", () => {
  it("alerts once for a station calling, and keeps its latest message", () => {
    let r = noteCaller([], decode("ZL2CH K1ABC FN42", "K1ABC", true), null, 1000);
    expect(r.isNew).toBe(true);
    expect(r.callers.map((c) => c.call)).toEqual(["K1ABC"]);
    r = noteCaller(r.callers, decode("ZL2CH K1ABC FN42", "K1ABC", true, -8), null, 16_000);
    expect(r.isNew).toBe(false);
    expect(r.callers).toHaveLength(1);
    expect([r.callers[0]!.snr, r.callers[0]!.since, r.callers[0]!.at]).toEqual([-8, 1000, 16_000]);
  });

  it("ignores messages to others, and the station already being worked", () => {
    expect(noteCaller([], decode("W9XYZ K1ABC -03", "K1ABC", false), null).isNew).toBe(false);
    const calling = noteCaller([], decode("ZL2CH K1ABC FN42", "K1ABC", true), null).callers;
    const r = noteCaller(calling, decode("ZL2CH K1ABC R-10", "K1ABC", true), "k1abc");
    expect(r).toEqual({ callers: [], isNew: false });
  });

  it("forgets callers after two minutes, or once they are being worked", () => {
    const callers = noteCaller([], decode("ZL2CH K1ABC FN42", "K1ABC", true), null, 0).callers;
    expect(expireCallers(callers, null, 119_000)).toHaveLength(1);
    expect(expireCallers(callers, null, 121_000)).toHaveLength(0);
    expect(expireCallers(callers, "K1ABC", 1000)).toHaveLength(0);
  });

  it("isn't news when the station is being worked with a suffix, just worked, or signing off", () => {
    expect(noteCaller([], decode("ZL2CH K1ABC/P R-10", "K1ABC/P", true), "K1ABC").isNew).toBe(false);
    expect(noteCaller([], decode("ZL2CH K1ABC R-10", "K1ABC", true), null, 0, ["K1ABC"]).isNew).toBe(false);
    expect(noteCaller([], decode("ZL2CH K1ABC RR73", "K1ABC", true), null).isNew).toBe(false);
    expect(noteCaller([], decode("ZL2CH K1ABC 73", "K1ABC", true), null).isNew).toBe(false);
    const callers = noteCaller([], decode("ZL2CH K1ABC FN42", "K1ABC", true), null, 0).callers;
    expect(expireCallers(callers, null, 1000, ["K1ABC"])).toHaveLength(0);
  });

  it("matches calls with and without a prefix or suffix", () => {
    expect(sameStation("RA0AF", "ra0af/p")).toBe(true);
    expect(sameStation("ZL/VK2ABC", "VK2ABC")).toBe(true);
    expect(sameStation("VK2ABC", "VK2ABD")).toBe(false);
    expect(isSignOff("ZL2CH K1ABC RR73")).toBe(true);
    expect(isSignOff("ZL2CH K1ABC -10")).toBe(false);
    // A callsign that happens to contain 73 isn't a sign-off.
    expect(isSignOff("ZL2CH 7Q73A FN42")).toBe(false);
  });
});
