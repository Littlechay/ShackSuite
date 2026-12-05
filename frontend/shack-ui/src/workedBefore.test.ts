import { describe, expect, it } from "vitest";
import type { Qso } from "./api";
import { confirmedBy, detailsFromLog, fillFromLog, isDupe, pastContacts } from "./workedBefore";

const qso = (over: Partial<Qso>): Qso =>
  ({ id: 1, callsign: "HZ1IQ", qso_date: "2026-01-01", time_on: "10:00:00", mode: "FT8", band: "20m", ...over }) as Qso;

describe("worked before", () => {
  const list = [
    qso({ id: 1, qso_date: "2025-03-01", name: "Ibrahim", grid: "" }),
    qso({ id: 2, qso_date: "2026-02-01", name: "", qth: "Ar Rass", grid: "LL15ru" }),
    qso({ id: 3, callsign: "HZ1IQX", qso_date: "2026-03-01", name: "Other" }),
  ];
  it("keeps only the exact callsign, newest first", () => {
    expect(pastContacts(list, "hz1iq").map((q) => q.id)).toEqual([2, 1]);
  });
  it("takes each detail from the newest QSO that has it", () => {
    expect(detailsFromLog(pastContacts(list, "HZ1IQ"))).toEqual({ name: "Ibrahim", qth: "Ar Rass", grid: "LL15ru" });
  });
  it("fills only empty fields and notes them", () => {
    const r = fillFromLog({ name: "Typed", qth: "", grid: "", country: "" }, {}, { name: "Ibrahim", qth: "Ar Rass" });
    expect(r.fields).toEqual({ name: "Typed", qth: "Ar Rass", grid: "", country: "" });
    expect(r.filled).toEqual({ qth: "Ar Rass" });
  });
  it("lists confirmations and spots duplicates", () => {
    expect(confirmedBy(qso({ lotw_qsl_rcvd: "Y", qsl_rcvd: "N", extra_fields: { APP_QRZLOG_STATUS: "C" } }))).toEqual(["LoTW", "QRZ"]);
    const today = [qso({ qso_date: "2026-12-05" })];
    expect(isDupe(today, "20m", "ft8", "2026-12-05")).toBe(true);
    expect(isDupe(today, "40m", "FT8", "2026-12-05")).toBe(false);
  });
});
