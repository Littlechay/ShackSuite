import { describe, expect, it } from "vitest";
import { ALL_BANDS, HF_BANDS, VHF_BANDS, bandChoices, stationBands } from "./bands";

describe("station bands", () => {
  const hf = ["160m", "80m", "40m", "30m", "20m", "15m", "10m", "6m"];

  it("splits the bands at 10 m and 6 m", () => {
    expect(HF_BANDS.at(-1)).toBe("10m");
    expect(VHF_BANDS[0]).toBe("6m");
    expect(HF_BANDS.length + VHF_BANDS.length).toBe(ALL_BANDS.length);
  });

  it("keeps only the station's bands, in the chart's order", () => {
    expect(stationBands(["20m", "80m", "2m"], hf)).toEqual(["80m", "20m"]);
  });

  it("shows everything when nothing is chosen", () => {
    expect(stationBands([], hf)).toEqual(hf);
    expect(stationBands(null, hf)).toEqual(hf);
  });

  it("shows everything when none of the chart's bands are worked", () => {
    expect(stationBands(["2m", "70cm"], hf)).toEqual(hf);
  });

  it("keeps the band being worked", () => {
    expect(stationBands(["20m"], hf, "160m")).toEqual(["160m", "20m"]);
  });

  it("offers the station's bands in a picker, and keeps a choice already made", () => {
    expect(bandChoices(["2m", "20m"], ["40m"])).toEqual(["20m", "2m"]);
    expect(bandChoices([], ["40m", "20m"])).toEqual(["40m", "20m"]);
    expect(bandChoices(["20m"], ["40m"], "160m", "", null)).toEqual(["160m", "20m"]);
  });
});
