import { describe, expect, it } from "vitest";
import {
  decodePasses,
  decodeToEntry,
  formatDial,
  type ActivityFilter,
  type NeedFilter,
  type SpotStatus,
  type Tier,
  type WsjtxDecode,
  type WsjtxLink,
} from "./index";

function decode(overrides: Partial<WsjtxDecode> = {}): WsjtxDecode {
  return {
    id: "WSJT-X",
    new: true,
    time: "12:34:15",
    snr: -12,
    dt: 0.3,
    df: 1234,
    mode: "~",
    message: "CQ K1ABC FN42",
    low_confidence: false,
    off_air: false,
    cq_call: "K1ABC",
    status: "atno",
    country: "United States",
    ...overrides,
  };
}

const link = {
  listener: "listening",
  connected: true,
  status: { id: "WSJT-X", dial_freq_hz: 14074000, mode: "FT8" },
} as unknown as WsjtxLink;

describe("WSJT-X helpers", () => {
  it("formats dial frequencies", () => {
    expect(formatDial(14074000)).toBe("14.074");
    expect(formatDial(14074500)).toBe("14.0745");
    expect(formatDial(7074000)).toBe("7.074");
    expect(formatDial(50313000)).toBe("50.313");
  });

  it("prepares the entry form for a CQ", () => {
    expect(decodeToEntry(decode(), link)).toEqual({
      callsign: "K1ABC",
      freq: "14.074",
      band: "20m",
      mode: "FT8",
      grid: "FN42",
    });
    // Without a status there is still a callsign to log.
    expect(decodeToEntry(decode({ message: "CQ DX K1ABC" }), null)).toEqual({ callsign: "K1ABC", freq: "" });
    expect(decodeToEntry(decode({ cq_call: null, message: "K1ABC G3XYZ -10" }), link)).toBeNull();
  });

  it("filters decodes by need and by what the sender is doing", () => {
    const heard = (call: string, tier: Tier, status: SpotStatus = "new_call") => ({
      call,
      grid: null,
      position: null,
      status,
      country: null,
      needs: [],
      tier,
    });
    const odd = decode({ cq_call: null, status: null, message: "TNX 73 GL", heard: null });
    const cqNeeded = decode({ message: "CQ K1ABC FN42", cq_call: "K1ABC", heard: heard("K1ABC", "dxcc", "atno") });
    const replyNeeded = decode({ cq_call: null, message: "G3XYZ K1ABC -10", heard: heard("K1ABC", "dxcc", "atno") });
    const endingWorked = decode({ cq_call: null, message: "G3XYZ K2AA RR73", heard: heard("K2AA", "worked", "worked") });
    const confirmed = decode({ message: "CQ K3AA FN20", cq_call: "K3AA", heard: heard("K3AA", "confirmed", "confirmed") });
    const all = [odd, cqNeeded, replyNeeded, endingWorked, confirmed];
    const pass = (need: NeedFilter, activity: ActivityFilter = "any") => all.map((d) => decodePasses(d, need, activity));
    expect(pass("all")).toEqual([true, true, true, true, true]);
    expect(pass("needed")).toEqual([false, true, true, false, false]);
    expect(pass("atno")).toEqual([false, true, true, false, false]);
    expect(pass("unconfirmed")).toEqual([false, true, true, true, false]);
    expect(pass("all", "cq")).toEqual([false, true, false, false, true]);
    expect(pass("all", "free")).toEqual([false, true, false, true, true]);
    expect(pass("needed", "free")).toEqual([false, true, false, false, false]);
  });
});
