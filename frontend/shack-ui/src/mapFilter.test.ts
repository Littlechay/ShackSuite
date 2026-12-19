import { describe, expect, it } from "vitest";
import { decodeTimeMs, logModes, modeGroup, modeMatches, passesFilter, radioBandMode, signalForMode } from "./mapFilter";

describe("map filter", () => {
  it("groups modes as the server does", () => {
    expect(modeGroup("CW")).toBe("cw");
    expect(modeGroup("ssb")).toBe("phone");
    expect(modeGroup("FM")).toBe("phone");
    expect(modeGroup("FT8")).toBe("digital");
    expect(modeGroup("PSK31")).toBe("digital");
  });

  it("matches a mode by group or by name", () => {
    expect(modeMatches("", null)).toBe(true);
    expect(modeMatches("digital", "FT8")).toBe(true);
    expect(modeMatches("digital", "CW")).toBe(false);
    expect(modeMatches("FT4", "MFSK")).toBe(true);
    expect(modeMatches("SSB", "usb")).toBe(true);
    expect(modeMatches("cw", null)).toBe(false);
  });

  it("needs both band and mode to pass", () => {
    expect(passesFilter({ band: "20m", mode: "cw" }, "20m", "CW")).toBe(true);
    expect(passesFilter({ band: "20m", mode: "cw" }, "40m", "CW")).toBe(false);
    expect(passesFilter({ band: "", mode: "" }, null, null)).toBe(true);
    expect(passesFilter({ band: "20m", mode: "" }, null, "CW")).toBe(false);
  });

  it("spells out groups for the log", () => {
    expect(logModes("")).toEqual([]);
    expect(logModes("phone")).toEqual(["SSB", "AM", "FM"]);
    expect(logModes("digital")).toContain("FT8");
    expect(logModes("FT4")).toEqual(["FT4", "MFSK"]);
  });

  it("reads the band and mode from the radio", () => {
    const modes = ["FT8", "FT4", "RTTY"];
    const rig = { link: "connected", band: "20m", freq_hz: 14_074_000, rig_mode: "PKTUSB" };
    const wsjtx = { connected: true, status: { dial_freq_hz: 14_074_000, mode: "FT8" } };
    expect(radioBandMode(rig, wsjtx, modes)).toEqual({ band: "20m", mode: "FT8", from: "radio" });
    expect(radioBandMode(rig, null, modes)).toEqual({ band: "20m", mode: "digital", from: "radio" });
    expect(radioBandMode({ ...rig, rig_mode: "LSB", band: null, freq_hz: 7_150_000 }, null, modes)).toEqual({
      band: "40m",
      mode: "phone",
      from: "radio",
    });
    expect(radioBandMode({ link: "off" }, wsjtx, modes)).toEqual({ band: "20m", mode: "FT8", from: "wsjtx" });
    expect(radioBandMode({ link: "off" }, { connected: false }, modes)).toBeNull();
  });

  it("chooses the forecast's kind of signal from the mode", () => {
    expect(signalForMode("cw")).toBe("cw");
    expect(signalForMode("phone")).toBe("ssb");
    expect(signalForMode("FT8")).toBe("ft8");
    expect(signalForMode("")).toBeNull();
  });

  it("reads a decode's clock time", () => {
    const now = Date.UTC(2026, 11, 19, 3, 10, 0);
    expect(decodeTimeMs("03:09:45", now)).toBe(Date.UTC(2026, 11, 19, 3, 9, 45));
    expect(decodeTimeMs("23:59:45", Date.UTC(2026, 11, 19, 0, 0, 10))).toBe(Date.UTC(2026, 11, 18, 23, 59, 45));
    expect(decodeTimeMs("nonsense", now)).toBeNull();
  });
});
