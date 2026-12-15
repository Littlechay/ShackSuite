import { describe, expect, it } from "vitest";
import { dxpedActivityQuery } from "./api";

describe("dxpedActivityQuery", () => {
  it("is empty with no filter", () => {
    expect(dxpedActivityQuery()).toBe("");
  });
  it("carries the window, bands, modes, sources and call", () => {
    expect(
      dxpedActivityQuery({ minutes: 15, bands: ["20m", "40m"], modes: ["digital"], sources: ["local", "rbn"], call: " vp8taa " }),
    ).toBe("?minutes=15&bands=20m%2C40m&modes=digital&sources=local%2Crbn&call=VP8TAA");
  });
});
