import { describe, expect, it } from "vitest";
import {
  createApi,
  spotClock,
  suspectText,
  spotMatches,
  spotToEntry,
  spotsQuery,
  subscribeEvents,
  isNeeded,
  statusPasses,
  STATUS_LABEL,
  type Spot,
} from "./index";

function spot(overrides: Partial<Spot> = {}): Spot {
  return {
    id: 1,
    source: "cluster",
    spotter: "K1ABC",
    dx_call: "VP8LP",
    freq_khz: 14074,
    band: "20m",
    mode: "FT8",
    comment: "CQ FT8",
    spotter_grid: null,
    spot_time: "2026-12-03T01:23:00Z",
    received_at: "2026-12-03T01:23:04.123Z",
    worked: { before: false, on_band: false, on_band_mode: false },
    status: "new_call",
    country: null,
    ...overrides,
  };
}

describe("spotsQuery", () => {
  it("builds the query string", () => {
    expect(spotsQuery()).toBe("");
    expect(spotsQuery({ bands: [], call: "  " })).toBe("");
    expect(
      spotsQuery({ bands: ["20m", "40m"], modes: ["FT8"], call: "vp8*", maxAgeMinutes: 60, limit: 300 }),
    ).toBe("band=20m%2C40m&mode=FT8&call=VP8*&max_age_minutes=60&limit=300".replace(/^/, "?"));
  });
});

describe("spotMatches", () => {
  it("applies band, mode and callsign tests like the server", () => {
    expect(spotMatches(spot(), {})).toBe(true);
    expect(spotMatches(spot(), { bands: ["20m"] })).toBe(true);
    expect(spotMatches(spot(), { bands: ["40m"] })).toBe(false);
    expect(spotMatches(spot({ band: null }), { bands: ["20m"] })).toBe(false);
    expect(spotMatches(spot(), { modes: ["CW"] })).toBe(false);
    expect(spotMatches(spot({ mode: null }), { modes: ["FT8"] })).toBe(false);
    expect(spotMatches(spot(), { call: "vp8" })).toBe(true); // a prefix
    expect(spotMatches(spot(), { call: "P8" })).toBe(false); // not a substring
    expect(spotMatches(spot(), { call: "VP8L*" })).toBe(true);
    expect(spotMatches(spot(), { call: "VP8?P" })).toBe(true);
    expect(spotMatches(spot(), { call: "VP8" + "?" })).toBe(false); // ? is exactly one character
    expect(spotMatches(spot({ dx_call: "G4A.C" }), { call: "G4AXC" })).toBe(false); // no regex leaks
  });
});

describe("status filter", () => {
  it("filters by status", () => {
    const atno = spot({ status: "atno" });
    const band = spot({ status: "new_band" });
    const call = spot({ status: "new_call" });
    const worked = spot({ status: "worked" });
    const confirmed = spot({ status: "confirmed" });
    expect([atno, band, call, worked, confirmed].map((s) => statusPasses(s, "all"))).toEqual([true, true, true, true, true]);
    expect([atno, band, call, worked, confirmed].map((s) => statusPasses(s, "atno"))).toEqual([true, false, false, false, false]);
    expect([atno, band, call, worked, confirmed].map((s) => statusPasses(s, "needed"))).toEqual([true, true, false, false, false]);
    expect([atno, band, call, worked, confirmed].map((s) => statusPasses(s, "unconfirmed"))).toEqual([true, true, true, true, false]);
    expect(isNeeded(spot({ status: "new_mode" }))).toBe(true);
  });

  it("names every status", () => {
    expect(STATUS_LABEL.atno).toBe("ATNO");
    expect(Object.keys(STATUS_LABEL)).toHaveLength(6);
  });
});

describe("spot display and entry", () => {
  it("shows the clock", () => {
    expect(spotClock(spot())).toBe("01:23");
  });

  it("prepares the entry form", () => {
    expect(spotToEntry(spot())).toEqual({
      callsign: "VP8LP",
      freq: "14.074",
      band: "20m",
      mode: "FT8",
    });
    // The locator at the end of a spot line is the spotter's, so it isn't the DX's grid.
    expect(spotToEntry(spot({ freq_khz: 7010.5, mode: null, spotter_grid: "FD54" }))).toEqual({
      callsign: "VP8LP",
      freq: "7.0105",
      band: "20m",
    });
    expect(spotToEntry(spot({ mode: "PSK31" }))).toMatchObject({ mode: "PSK", submode: "PSK31" });
  });
});

describe("api client for the cluster", () => {
  it("lists spots with the filter", async () => {
    const calls: string[] = [];
    const impl = (async (url: string) => {
      calls.push(url);
      return new Response(JSON.stringify({ spots: [] }), { status: 200 });
    }) as unknown as typeof fetch;
    await createApi("http://host:1", impl).listSpots({ bands: ["20m"], limit: 5 });
    expect(calls[0]).toBe("http://host:1/api/v1/spots?band=20m&limit=5");
  });

  it("sends commands as JSON", async () => {
    let seen: RequestInit | undefined;
    const impl = (async (_url: string, init?: RequestInit) => {
      seen = init;
      return new Response(null, { status: 204 });
    }) as unknown as typeof fetch;
    await createApi("http://host:1", impl).clusterCommand("sh/dx 5");
    expect(seen?.method).toBe("POST");
    expect(seen?.body).toBe('{"command":"sh/dx 5"}');
  });
});

describe("subscribeEvents", () => {
  class FakeSource {
    static last: FakeSource;
    url: string;
    closed = false;
    onopen: ((e: Event) => void) | null = null;
    onerror: ((e: Event) => void) | null = null;
    listeners = new Map<string, (e: MessageEvent<string>) => void>();
    constructor(url: string) {
      this.url = url;
      FakeSource.last = this;
    }
    addEventListener(name: string, listener: (e: MessageEvent<string>) => void) {
      this.listeners.set(name, listener);
    }
    close() {
      this.closed = true;
    }
    emit(name: string, data: string) {
      this.listeners.get(name)?.({ data } as MessageEvent<string>);
    }
  }

  it("passes parsed events to the handlers, ignores bad ones, and stops", () => {
    const seen: unknown[] = [];
    const stop = subscribeEvents(
      "http://host:1/",
      { onSpot: (s) => seen.push(s.dx_call), onStatus: (s) => seen.push(s.state), onLine: (l) => seen.push(l.text) },
      FakeSource,
    );
    const source = FakeSource.last;
    expect(source.url).toBe("http://host:1/api/v1/events");
    source.emit("spot", JSON.stringify(spot()));
    source.emit("spot", "{not json");
    source.emit("cluster_status", '{"state":"connected"}');
    source.emit("cluster_line", '{"text":"hello"}');
    expect(seen).toEqual(["VP8LP", "connected", "hello"]);
    stop();
    expect(source.closed).toBe(true);
  });
});

describe("suspectText", () => {
  it("says why a callsign may be misread", () => {
    expect(suspectText("not_a_callsign")).toBe("not a possible callsign");
    expect(suspectText("one_skimmer")).toBe("only one skimmer has heard it");
    expect(suspectText("other")).toBe("other");
  });
});
