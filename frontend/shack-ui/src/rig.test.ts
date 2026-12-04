import { describe, expect, it } from "vitest";
import { formatFreq, logModeFor, meterFraction, parseFreq, sUnits } from "./rig";

describe("rig display", () => {
  it("shows and reads frequencies as the server does", () => {
    expect(formatFreq(14_074_000)).toBe("14.074.00");
    expect(formatFreq(7_001_230)).toBe("7.001.23");
    expect(parseFreq("14.074")).toBe(14_074_000);
    expect(parseFreq("14074")).toBe(14_074_000);
    expect(parseFreq("14074.5")).toBe(14_074_500);
    expect(parseFreq("14.074.50")).toBe(14_074_500);
    expect(parseFreq("7 074 kHz")).toBe(7_074_000);
    expect(parseFreq("145.8 MHz")).toBe(145_800_000);
    expect(parseFreq("1,840")).toBe(1_840_000);
    expect(parseFreq("nonsense")).toBeNull();
    expect(parseFreq("")).toBeNull();
    expect(parseFreq("0.01")).toBeNull();
  });

  it("gives S units and meter positions", () => {
    expect([sUnits(0), sUnits(-6), sUnits(-32), sUnits(-60), sUnits(20)]).toEqual(["S9", "S8", "S4", "S0", "S9+20"]);
    expect([meterFraction(-54), meterFraction(0), meterFraction(60), meterFraction(-80)]).toEqual([0, 0.6, 1, 0]);
  });

  it("maps rig modes to log modes", () => {
    expect(logModeFor("usb")).toEqual({ mode: "SSB", submode: "USB" });
    expect(logModeFor("CWR")).toEqual({ mode: "CW", submode: null });
    expect(logModeFor("PKTUSB")).toBeNull();
    expect(logModeFor(null)).toBeNull();
  });
});
