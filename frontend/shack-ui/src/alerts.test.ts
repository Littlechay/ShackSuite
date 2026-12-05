import { describe, expect, it } from "vitest";
import { AlertGate, QUIET_FOR_MS, soundFor } from "./index";

describe("alert sounds", () => {
  it("picks the watch list first, then a new country, then another country need", () => {
    expect(soundFor("dxcc", "Bouvet")).toBe("watch");
    expect(soundFor("dxcc", null)).toBe("dxcc");
    expect(soundFor("dxcc_unconfirmed", undefined)).toBe("country");
    expect(soundFor("slot", null)).toBe("country");
    expect(soundFor("award", null)).toBeNull();
    expect(soundFor("new_call", null)).toBeNull();
  });

  it("lets each station sound once in a while", () => {
    const gate = new AlertGate();
    expect(gate.pass("dxcc|VP8LP|20m", 0)).toBe(true);
    expect(gate.pass("dxcc|VP8LP|20m", 60_000)).toBe(false);
    expect(gate.pass("dxcc|VP8LP|40m", 60_000)).toBe(true);
    expect(gate.pass("dxcc|VP8LP|20m", QUIET_FOR_MS + 1)).toBe(true);
  });
});
