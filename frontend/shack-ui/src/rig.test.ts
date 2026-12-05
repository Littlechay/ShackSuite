import { describe, expect, it } from "vitest";
import { formatFreq, logModeFor, meterFraction, parseFreq, rigMeter, sUnits, wsjtDial } from "./rig";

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

describe("rigMeter", () => {
  const base = { ptt: false, tx_timeout_s: 180 };
  it("shows strength, or an empty place holder, when receiving", () => {
    expect(rigMeter({ ...base, strength_db: 0 })).toMatchObject({ tx: false, label: "S9", reading: true });
    expect(rigMeter(base)).toMatchObject({ fraction: 0, label: "S —", reading: false });
  });
  it("shows power, SWR and ALC when transmitting, or the time against the limit", () => {
    expect(rigMeter({ ...base, ptt: true, power: 0.5, swr: 1.25, alc: 0.1 }, 12)).toMatchObject({
      tx: true,
      fraction: 0.5,
      label: "TX 0:12 · PO 50% · SWR 1.3 · ALC 10%",
    });
    expect(rigMeter({ ...base, ptt: true, power_w: 40 }, 3)).toMatchObject({ fraction: 0.4, label: "TX 0:03 · PO 40 W" });
    const bare = rigMeter({ ...base, ptt: true }, 90);
    expect(bare.label).toBe("TX 1:30");
    expect(bare.fraction).toBeCloseTo(0.5);
  });
});

describe("wsjtDial", () => {
  it("finds the usual dial and the audio offset", () => {
    expect(wsjtDial(14075.5, "FT8")).toEqual({ dialHz: 14_074_000, rxDf: 1500 });
    expect(wsjtDial(7049.1, "ft4")).toEqual({ dialHz: 7_047_500, rxDf: 1600 });
    expect(wsjtDial(14074.05, "FT8")).toBeNull();
    expect(wsjtDial(14200, "FT8")).toBeNull();
    expect(wsjtDial(14075.5, "CW")).toBeNull();
  });
});
