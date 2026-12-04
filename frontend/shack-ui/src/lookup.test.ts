import { describe, expect, it } from "vitest";
import type { CallsignInfo } from "./api";
import { applyLookup, compareWithLookup, lookupChanges, lookupWorthy } from "./lookup";

const info = (over: Partial<CallsignInfo> = {}): CallsignInfo => ({
  callsign: "AA7BQ",
  name: "Fred Lloyd",
  qth: "Scottsdale",
  grid: "DM32af",
  country: "United States",
  source: "qrz",
  fetched_at: "2026-12-04T00:00:00Z",
  stale: false,
  ...over,
});
const empty = { name: "", qth: "", grid: "", country: "" };

describe("filling the entry form from a lookup", () => {
  it("fills empty fields", () => {
    const { fields, filled } = applyLookup(empty, {}, info());
    expect(fields).toEqual({ name: "Fred Lloyd", qth: "Scottsdale", grid: "DM32af", country: "United States" });
    expect(filled).toEqual(fields);
  });

  it("never overwrites what the operator typed", () => {
    const typed = { ...empty, name: "Fred", grid: "DM33" };
    const { fields, filled } = applyLookup(typed, {}, info());
    expect(fields.name).toBe("Fred");
    expect(fields.grid).toBe("DM33");
    expect(fields.qth).toBe("Scottsdale");
    expect(filled).toEqual({ qth: "Scottsdale", country: "United States" });
  });

  it("replaces an earlier lookup's details when the callsign changes", () => {
    const first = applyLookup(empty, {}, info());
    const second = applyLookup(first.fields, first.filled, info({ name: "Jane Doe", qth: null, grid: "IO91" }));
    expect(second.fields).toEqual({ name: "Jane Doe", qth: "", grid: "IO91", country: "United States" });
  });

  it("clears an earlier lookup's details when the new callsign isn't found", () => {
    const first = applyLookup(empty, {}, info());
    const edited = { ...first.fields, qth: "Phoenix" };
    const second = applyLookup(edited, first.filled, null);
    expect(second.fields).toEqual({ name: "", qth: "Phoenix", grid: "", country: "" });
  });

  it("ignores a locator that isn't one", () => {
    expect(applyLookup(empty, {}, info({ grid: "nowhere" })).fields.grid).toBe("");
  });
});

describe("what is worth looking up", () => {
  it("needs something callsign-shaped", () => {
    for (const ok of ["G4ABC", "zl2ch", "VP8/G4ABC", "K1A", "3Y0J"]) expect(lookupWorthy(ok), ok).toBe(true);
    for (const no of ["", "G4", "ABC", "1234", "G4 ABC", "G4ABC?"]) expect(lookupWorthy(no), no).toBe(false);
  });
});

describe("comparing a logged QSO with a lookup", () => {
  const full = info({ state: "AZ", dxcc: 291, iota: null });

  it("fills what the log lacks and leaves out what matches", () => {
    const r = compareWithLookup({ name: "fred  LLOYD", qth: null, grid: "" }, full);
    expect(r.fills.map((d) => d.field)).toEqual(["qth", "grid", "state", "country", "dxcc"]);
    expect(r.conflicts).toEqual([]);
    expect(r.fills.find((d) => d.field === "dxcc")?.value).toBe(291);
  });

  it("reports disagreements rather than overwriting them", () => {
    const r = compareWithLookup({ name: "Fred", grid: "DM32", country: "United States", dxcc: 291 }, full);
    expect(r.conflicts.map((d) => [d.field, d.log, d.qrz])).toEqual([
      ["name", "Fred", "Fred Lloyd"],
      ["grid", "DM32", "DM32af"],
    ]);
  });

  it("ignores what QRZ.com doesn't have, and grids that aren't locators", () => {
    const r = compareWithLookup({}, info({ name: null, qth: " ", grid: "nonsense", country: null }));
    expect(r.fills).toEqual([]);
  });

  it("sends the fills and only the conflicts chosen from QRZ.com", () => {
    const r = compareWithLookup({ name: "Fred", grid: "DM32" }, full);
    expect(lookupChanges(r, new Set(["grid"]))).toEqual({
      qth: "Scottsdale", grid: "DM32af", state: "AZ", country: "United States", dxcc: 291,
    });
  });
});
