import { describe, expect, it } from "vitest";
import {
  ApiError,
  bandForFreq,
  createApi,
  importQuery,
  defaultRst,
  normaliseDate,
  normaliseTime,
  utcDate,
  utcTime,
} from "./index";

function fakeFetch(responses: Array<Response | Error>) {
  const calls: Array<{ url: string; init?: RequestInit }> = [];
  const impl = (async (url: string, init?: RequestInit) => {
    calls.push({ url, init });
    const next = responses.shift();
    if (next === undefined) throw new Error("unexpected request");
    if (next instanceof Error) throw next;
    return next;
  }) as unknown as typeof fetch;
  return { impl, calls };
}

const jsonResponse = (body: unknown, status = 200) =>
  new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });

describe("bandForFreq", () => {
  it("finds bands", () => {
    expect(bandForFreq(14.074)).toBe("20m");
    expect(bandForFreq(7.04)).toBe("40m");
    expect(bandForFreq(145.5)).toBe("2m");
    expect(bandForFreq(432.1)).toBe("70cm");
    expect(bandForFreq(50.313)).toBe("6m");
  });
  it("returns null outside the bands", () => {
    expect(bandForFreq(13.0)).toBeNull();
    expect(bandForFreq(Number.NaN)).toBeNull();
  });
});

describe("entry helpers", () => {
  it("normalises times", () => {
    expect(normaliseTime("1234")).toBe("12:34");
    expect(normaliseTime("123456")).toBe("12:34:56");
    expect(normaliseTime("12:34")).toBe("12:34");
    expect(normaliseTime(" 12:34:56 ")).toBe("12:34:56");
    expect(normaliseTime("12")).toBeNull();
    expect(normaliseTime("ab:cd")).toBeNull();
  });
  it("normalises dates", () => {
    expect(normaliseDate("20260131")).toBe("2026-01-31");
    expect(normaliseDate("2026-01-31")).toBe("2026-01-31");
    expect(normaliseDate("31/01/2026")).toBeNull();
  });
  it("gives UTC date and time", () => {
    const d = new Date("2026-01-31T23:59:58Z");
    expect(utcDate(d)).toBe("2026-01-31");
    expect(utcTime(d)).toBe("23:59:58");
  });
  it("suggests a report for the mode", () => {
    expect(defaultRst("cw")).toBe("599");
    expect(defaultRst("SSB")).toBe("59");
    expect(defaultRst("FT8")).toBe("-10");
  });
});

describe("api client", () => {
  it("calls the versioned path and returns JSON", async () => {
    const { impl, calls } = fakeFetch([jsonResponse({ total: 0, limit: 10, offset: 5, items: [] })]);
    const api = createApi("http://host:1/", impl);
    const list = await api.listQsos(10, 5);
    expect(list.total).toBe(0);
    expect(calls[0]?.url).toBe("http://host:1/api/v1/qsos?limit=10&offset=5");
  });

  it("surfaces the server's error message", async () => {
    const { impl } = fakeFetch([jsonResponse({ error: "band or freq is required" }, 400)]);
    const api = createApi("http://host:1", impl);
    const error = await api.createQso({}).catch((e: unknown) => e);
    expect(error).toBeInstanceOf(ApiError);
    expect((error as ApiError).status).toBe(400);
    expect((error as ApiError).message).toBe("band or freq is required");
  });

  it("explains when the server can't be reached", async () => {
    const { impl } = fakeFetch([new TypeError("Failed to fetch")]);
    const error = await createApi("http://host:1", impl).health().catch((e: unknown) => e);
    expect((error as ApiError).status).toBe(0);
    expect((error as ApiError).message).toContain("http://host:1");
  });

  it("treats missing station settings as null", async () => {
    const { impl } = fakeFetch([jsonResponse({ error: "not set" }, 404)]);
    expect(await createApi("http://host:1", impl).getStation()).toBeNull();
  });

  it("sends JSON bodies with the right method", async () => {
    const { impl, calls } = fakeFetch([jsonResponse({ id: 1 })]);
    await createApi("http://host:1", impl).createQso({ callsign: "G4ABC" });
    expect(calls[0]?.init?.method).toBe("POST");
    expect(calls[0]?.init?.body).toBe('{"callsign":"G4ABC"}');
  });

  it("reads the export filename", async () => {
    const response = new Response("adif text", {
      headers: { "Content-Disposition": 'attachment; filename="log.adi"' },
    });
    const { impl } = fakeFetch([response]);
    const exported = await createApi("http://host:1", impl).exportAdif();
    expect(exported).toEqual({ text: "adif text", filename: "log.adi" });
  });
});

describe("import options", () => {
  it("builds the query string", () => {
    expect(importQuery()).toBe("");
    expect(importQuery({ mode: "merge" })).toBe("?mode=merge");
    expect(importQuery({ mode: "overwrite", dryRun: true, timeToleranceMinutes: 0 })).toBe(
      "?mode=overwrite&dry_run=true&time_tolerance_minutes=0",
    );
    expect(importQuery({ dryRun: false })).toBe("");
  });

  it("sends the options with the file", async () => {
    const { impl, calls } = fakeFetch([jsonResponse({ imported: 0 })]);
    await createApi("http://host:1", impl).importAdif("<EOR>", { mode: "skip", dryRun: true });
    expect(calls[0]?.url).toBe("http://host:1/api/v1/adif/import?mode=skip&dry_run=true");
    expect(calls[0]?.init?.method).toBe("POST");
  });
});
