import { describe, expect, it } from "vitest";
import type { Equipment } from "./api";
import {
  ANTENNA_KINDS,
  antennaFor,
  antennasFor,
  defaultAntenna,
  defaultModel,
  describeAntenna,
  newId,
  powerInUse,
  qsoEquipment,
} from "./equipment";

const kit = (): Equipment => ({
  radios: [
    { id: "r1", name: "IC-7300", power_w: 100 },
    { id: "r2", name: "KX2", power_w: 10 },
  ],
  antennas: [
    { id: "a1", name: "3-el Yagi", bands: ["20m", "15m"], antenna: defaultAntenna("yagi") },
    { id: "a2", name: "Fan dipole", bands: ["40m", "20m"], antenna: defaultAntenna("dipole") },
    { id: "a3", name: "Vertical", bands: [], antenna: defaultAntenna("vertical") },
  ],
  in_use: { radio: null, power_w: null, antennas: {} },
  far_end: { power_w: 100, antenna: defaultAntenna("reference") },
  two_way: true,
});

describe("equipment", () => {
  it("chooses antennas by band, as the server does", () => {
    const e = kit();
    expect(antennaFor(e, "20m")?.id).toBe("a1");
    expect(antennaFor(e, "40m")?.id).toBe("a2");
    expect(antennaFor(e, "160m")?.id).toBe("a3");
    e.in_use!.antennas = { "20m": "a2", "40m": "a1" };
    expect(antennaFor(e, "20m")?.id).toBe("a2");
    // The Yagi isn't for 40 m, so the choice is passed over.
    expect(antennaFor(e, "40m")?.id).toBe("a2");
    expect(antennasFor(e, "40m").map((a) => a.id)).toEqual(["a2", "a3"]);
  });

  it("takes power from the radio unless it is set", () => {
    const e = kit();
    expect(powerInUse(e)).toBe(100);
    e.in_use!.radio = "r2";
    expect(qsoEquipment(e, "15m")).toEqual({ rig: "KX2", antenna: "3-el Yagi", power: 10 });
    e.in_use!.power_w = 5;
    expect(powerInUse(e)).toBe(5);
    expect(qsoEquipment(null, "20m")).toEqual({ rig: null, antenna: null, power: null });
  });

  it("gives every type its figures and a description", () => {
    for (const k of ANTENNA_KINDS) {
      const m = defaultModel(k.type) as Record<string, unknown>;
      for (const p of k.params) expect(m[p.key]).toBe(p.value);
      expect(describeAntenna({ ...defaultAntenna(), model: defaultModel(k.type) })).not.toMatch(/undefined/);
    }
    expect(describeAntenna(defaultAntenna("yagi"))).toBe("3-el Yagi at 15 m");
    expect(describeAntenna(defaultAntenna("vertical"))).toBe("Ground-mounted vertical");
  });

  it("makes ids that aren't taken", () => {
    expect(newId("a", [{ id: "a1" }, { id: "a2" }])).toBe("a3");
    expect(newId("a", [{ id: "a2" }])).toBe("a3");
  });
});
