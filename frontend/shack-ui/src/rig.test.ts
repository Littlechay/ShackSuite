import { describe, expect, it } from "vitest";
import {
  controlsInGroup,
  dcsLabel,
  formatFreq,
  formatOffset,
  levelText,
  logModeFor,
  meterFraction,
  parseFreq,
  rigBands,
  rigMeter,
  rigModeChoices,
  rigOn,
  rigSetting,
  sUnits,
  wsjtDial,
} from "./rig";
import type { RigFeatures, RigLevelFeature } from "./api";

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

const power: RigLevelFeature = {
  id: "level.RFPOWER", label: "Power", group: "transmit", read: true, choices: [],
  min: 0.05, max: 1, step: 0.01, percent: true, full_scale_w: 15,
};
const preamp: RigLevelFeature = {
  id: "level.PREAMP", label: "Preamp", group: "receive", read: true,
  choices: [{ value: 0, label: "Off" }, { value: 14, label: "14 dB" }],
  min: 0, max: 20, step: 10, percent: false, full_scale_w: null,
};
const k2: RigFeatures = {
  modes: ["CW", "USB", "LSB", "CWR", "PKTLSB", "PKTUSB"],
  vfos: [], vfo_ops: [], funcs: [
    { id: "func.NB", label: "Noise blanker", group: "receive", read: true },
    { id: "func.LOCK", label: "Dial lock", group: "general", read: true },
  ],
  levels: [preamp, power], tune: true,
  bands: ["160m", "80m", "40m", "30m", "20m", "17m", "15m", "12m", "10m"],
};

describe("the radio's other controls", () => {
  it("reads settings from the state", () => {
    const rig = { controls: { split: { value: 1, read: false }, "func.NB": { value: 0, read: true } } };
    expect(rigSetting(rig, "split")?.read).toBe(false);
    expect(rigOn(rig, "split")).toBe(true);
    expect(rigOn(rig, "func.NB")).toBe(false);
    expect(rigOn(rig, "rit")).toBeNull();
    expect(rigOn(null, "rit")).toBeNull();
  });

  it("shows offsets and levels", () => {
    expect([formatOffset(120), formatOffset(-1250), formatOffset(0), formatOffset(2000)]).toEqual([
      "+120 Hz", "−1.25 kHz", "0 Hz", "+2.0 kHz",
    ]);
    expect(levelText(power, 0.5)).toBe("50% · 8 W");
    expect(levelText(preamp, 14)).toBe("14 dB");
    expect(levelText(preamp, null)).toBe("—");
  });

  it("groups controls and offers the radio's modes and bands", () => {
    expect(controlsInGroup(k2, "receive").funcs.map((f) => f.id)).toEqual(["func.NB"]);
    expect(controlsInGroup(k2, "transmit").levels).toEqual([power]);
    expect(controlsInGroup(null, "general")).toEqual({ funcs: [], levels: [] });
    expect(rigModeChoices(k2.modes, "USB").map((m) => m.mode)).toEqual(["USB", "LSB", "CW", "CWR", "PKTUSB", "PKTLSB"]);
    expect(rigModeChoices(k2.modes, "AM")[0]!.mode).toBe("AM");
    expect(rigModeChoices([], null).length).toBeGreaterThan(5);
    expect(rigBands(k2, [], "20m")).toEqual(k2.bands);
    expect(rigBands(k2, ["20m", "2m"], "40m")).toEqual(["40m", "20m"]);
    expect(dcsLabel(23)).toBe("023");
  });
});
