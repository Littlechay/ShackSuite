import { describe, expect, it } from "vitest";
import { decodeInstant, describeSnr, SnrHistory, snrDirection, sparkline, type SnrSample } from "./index";

const T0 = Date.UTC(2026, 11, 10, 8, 0, 0);
const at = (seconds: number, snr: number): SnrSample => ({ t: T0 + seconds * 1000, snr });

describe("decodeInstant", () => {
  it("places a decode on today's UTC date", () => {
    const now = new Date(Date.UTC(2026, 11, 10, 8, 0, 20));
    expect(decodeInstant("08:00:15", now)).toBe(Date.UTC(2026, 11, 10, 8, 0, 15));
  });
  it("keeps FT4's half seconds", () => {
    const now = new Date(Date.UTC(2026, 11, 10, 8, 0, 20));
    expect(decodeInstant("08:00:07.5", now)).toBe(Date.UTC(2026, 11, 10, 8, 0, 7, 500));
  });
  it("puts a decode from just before midnight on the day before", () => {
    const now = new Date(Date.UTC(2026, 11, 10, 0, 0, 5));
    expect(decodeInstant("23:59:45", now)).toBe(Date.UTC(2026, 11, 9, 23, 59, 45));
  });
  it("gives the same instant whenever it is worked out", () => {
    const a = decodeInstant("08:00:15", new Date(Date.UTC(2026, 11, 10, 8, 0, 16)));
    const b = decodeInstant("08:00:15", new Date(Date.UTC(2026, 11, 10, 8, 1, 30)));
    expect(a).toBe(b);
  });
});

describe("SnrHistory", () => {
  it("keeps samples in time order, whatever order they arrive in", () => {
    const h = new SnrHistory();
    h.add("k1abc", T0 + 30_000, -10);
    h.add("K1ABC", T0, -14);
    h.add("K1ABC", T0 + 15_000, -12);
    expect(h.get("K1ABC").map((s) => s.snr)).toEqual([-14, -12, -10]);
  });
  it("counts the same decode once", () => {
    const h = new SnrHistory();
    expect(h.add("K1ABC", T0, -14)).toBe(true);
    expect(h.add("K1ABC", T0, -14)).toBe(false);
    expect(h.get("K1ABC")).toHaveLength(1);
  });
  it("starts a new run after a long silence", () => {
    const h = new SnrHistory({ gapMs: 60_000 });
    h.add("K1ABC", T0, -20);
    h.add("K1ABC", T0 + 15_000, -18);
    h.add("K1ABC", T0 + 200_000, -5);
    expect(h.get("K1ABC").map((s) => s.snr)).toEqual([-5]);
  });
  it("lets go of samples older than keepMs and beyond maxSamples", () => {
    const h = new SnrHistory({ keepMs: 60_000, gapMs: 1e9 });
    for (let i = 0; i <= 8; i++) h.add("K1ABC", T0 + i * 15_000, -i);
    expect(h.get("K1ABC").map((s) => s.t - T0)).toEqual([60_000, 75_000, 90_000, 105_000, 120_000]);
    const few = new SnrHistory({ maxSamples: 3 });
    for (let i = 0; i < 6; i++) few.add("K1ABC", T0 + i * 15_000, -i);
    expect(few.get("K1ABC").map((s) => s.snr)).toEqual([-3, -4, -5]);
  });
  it("forgets stations not heard for a while", () => {
    const h = new SnrHistory({ gapMs: 60_000 });
    h.add("K1ABC", T0, -10);
    h.add("JA1XYZ", T0 + 50_000, -10);
    expect(h.prune(T0 + 90_000)).toBe(true);
    expect(h.get("K1ABC")).toEqual([]);
    expect(h.get("JA1XYZ")).toHaveLength(1);
    expect(h.prune(T0 + 90_000)).toBe(false);
  });
});

describe("sparkline", () => {
  const box = { width: 60, height: 16, pad: 0, minSpanDb: 10 };
  it("draws louder higher, time left to right", () => {
    const s = sparkline([at(0, -20), at(15, -10), at(30, 0)], box)!;
    expect(s.path).toBe("M0 16 L30 8 L60 0");
    expect(s.last).toEqual({ x: 60, y: 0 });
  });
  it("keeps a steady signal flat in the middle", () => {
    const s = sparkline([at(0, -12), at(15, -12)], box)!;
    expect(s.path).toBe("M0 8 L60 8");
    expect([s.low, s.high]).toEqual([-17, -7]);
  });
  it("puts a single sample at the right", () => {
    expect(sparkline([at(0, -12)], box)!.last).toEqual({ x: 60, y: 8 });
  });
  it("breaks the line over a silence", () => {
    const s = sparkline([at(0, -20), at(15, -10), at(300, -10), at(315, 0)], { ...box, breakMs: 90_000 })!;
    expect(s.path.split("M")).toHaveLength(3);
  });
  it("gives nothing with no samples", () => {
    expect(sparkline([], box)).toBeNull();
  });
});

describe("direction and description", () => {
  it("tells rising from falling from steady", () => {
    expect(snrDirection([at(0, -20), at(15, -18), at(30, -10), at(45, -8)])).toBe("rising");
    expect(snrDirection([at(0, -8), at(15, -10), at(30, -18), at(45, -20)])).toBe("falling");
    expect(snrDirection([at(0, -10), at(15, -11), at(30, -9), at(45, -10)])).toBe("steady");
    expect(snrDirection([at(0, -10), at(15, -2)])).toBeNull();
  });
  it("describes the history in a sentence", () => {
    expect(describeSnr([at(0, -12)])).toBe("Heard once so far, −12 dB");
    expect(describeSnr([at(0, -21), at(300, -14), at(600, -6), at(720, -8)])).toBe(
      "Heard for 12 min, 4 decodes, −21 to −6 dB, now −8 dB, rising",
    );
  });
});
