import { describe, expect, it } from "vitest";
import { decodePasses, decodeToEntry, formatDial, type WsjtxDecode, type WsjtxLink } from "./index";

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

  it("filters decodes", () => {
    const reply = decode({ cq_call: null, status: null });
    const worked = decode({ status: "worked" });
    expect(decodePasses(reply, "all")).toBe(true);
    expect(decodePasses(reply, "cq")).toBe(false);
    expect(decodePasses(worked, "cq")).toBe(true);
    expect(decodePasses(worked, "needed")).toBe(false);
    expect(decodePasses(decode({ status: "new_band" }), "needed")).toBe(true);
    expect(decodePasses(decode({ status: "new_call" }), "needed")).toBe(false);
  });
});
