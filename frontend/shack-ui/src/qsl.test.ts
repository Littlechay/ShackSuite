import { describe, expect, it } from "vitest";
import type { Qso } from "./api";
import { qslConfirmedBy, isConfirmed, parseLogSearch, qslBadges, qslChange, qslMark, rowTint } from "./qsl";
import { qsoFilterActive, qsoQuery } from "./api";

function qso(fields: Partial<Qso>): Qso {
  return {
    id: 1,
    callsign: "K3RH",
    mode: "FT8",
    qso_date: "2026-12-07",
    time_on: "07:46:30",
    created_at: "",
    updated_at: "",
    ...fields,
  } as Qso;
}

describe("QSL marks", () => {
  it("reads each service's state", () => {
    const q = qso({
      lotw_qsl_sent: "Y",
      lotw_qsl_rcvd: "Y",
      lotw_rcvd_date: "2026-12-07",
      qsl_sent: "R",
      eqsl_qsl_rcvd: "V",
      qrz_upload_status: "M",
    });
    expect(qslMark(q, "lotw")).toBe("rcvd");
    expect(qslMark(q, "card")).toBe("to_send");
    expect(qslMark(q, "eqsl")).toBe("verified");
    expect(qslMark(q, "qrz")).toBe("sent");
    expect(qslBadges(q)[0]?.title).toBe("LoTW: confirmed 2026-12-07");
  });

  it("counts QRZ confirmations from the logbook's status", () => {
    const q = qso({ extra_fields: { APP_QRZLOG_STATUS: "C" } } as Partial<Qso>);
    expect(qslConfirmedBy(q)).toEqual(["qrz"]);
    expect(isConfirmed(q, ["lotw", "card"])).toBe(false);
    expect(isConfirmed(q, ["qrz"])).toBe(true);
  });

  it("tints rows by what counts", () => {
    expect(rowTint(qso({ qsl_rcvd: "Y" }), ["card"])).toBe("confirmed");
    expect(rowTint(qso({ qsl_rcvd: "Y" }), ["lotw"])).toBe("none");
    expect(rowTint(qso({ qsl_sent: "Y" }), ["lotw"])).toBe("awaiting");
    expect(rowTint(qso({ lotw_qsl_rcvd: "V" }), ["lotw"])).toBe("verified");
  });

  it("builds the change for a status", () => {
    expect(qslChange("card", "sent", "Y", "2026-12-08", "B")).toEqual({
      qsl_sent: "Y",
      qsl_sent_date: "2026-12-08",
      qsl_sent_via: "B",
    });
    expect(qslChange("lotw", "rcvd", "Y", "2026-12-08")).toEqual({
      lotw_qsl_rcvd: "Y",
      lotw_rcvd_date: "2026-12-08",
    });
    expect(qslChange("eqsl", "sent", null, "2026-12-08")).toEqual({
      eqsl_qsl_sent: null,
      eqsl_sent_date: null,
    });
  });
});

describe("the log's search box", () => {
  it("reads callsigns, words and tokens", () => {
    expect(parseLogSearch("vk*")).toMatchObject({ call: "VK*", qsl: [] });
    expect(parseLogSearch("zl3ab")).toMatchObject({ call: "ZL3AB" });
    expect(parseLogSearch("rotorua park")).toMatchObject({ text: "rotorua park" });
    expect(parseLogSearch("band:20m,40m mode:cw !lotw card:to_send country:new_zealand")).toEqual({
      bands: ["20m", "40m"],
      modes: ["CW"],
      qsl: ["lotw:not_rcvd", "card:to_send"],
      country: "new zealand",
      unknown: [],
    });
    expect(parseLogSearch("from:2026-01-01 bogus:1 qrz:queued").unknown).toEqual(["bogus:1", "qrz:queued"]);
  });
});

describe("the QSO query", () => {
  it("carries confirmation filters and order", () => {
    expect(qsoQuery({ qsl: ["lotw:rcvd"], confirmBy: ["lotw", "qrz"], sort: "call", dir: "asc" }, 50, 0)).toBe(
      "?limit=50&offset=0&qsl=lotw%3Arcvd&confirm_by=lotw%2Cqrz&sort=call&dir=asc",
    );
  });

  it("doesn't count order or sources alone as filtering", () => {
    expect(qsoFilterActive({ sort: "call", confirmBy: ["lotw"] })).toBe(false);
    expect(qsoFilterActive({ confirmed: true, confirmBy: ["lotw"] })).toBe(true);
    expect(qsoFilterActive({ qsl: ["card:to_send"] })).toBe(true);
  });
});

describe("Club Log", () => {
  it("shows uploads and matches, and the search box knows it", async () => {
    const { qslMark, parseLogSearch } = await import("./qsl");
    const q = {
      clublog_upload_status: "Y",
      extra_fields: { APP_CLUBLOG_MATCH: "Y", APP_CLUBLOG_MATCH_DATE: "2026-12-09" },
    } as unknown as import("./api").Qso;
    expect(qslMark(q, "clublog")).toBe("rcvd");
    expect(qslMark({ clublog_upload_status: "Y" } as unknown as import("./api").Qso, "clublog")).toBe("sent");
    expect(parseLogSearch("clublog:rcvd !cl").qsl).toEqual(["clublog:rcvd", "clublog:not_rcvd"]);
    expect(parseLogSearch("clublog:to_send").unknown).toEqual(["clublog:to_send"]);
  });
});
