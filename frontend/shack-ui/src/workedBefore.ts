import type { Qso } from "./api";
import type { ContactFields } from "./lookup";

/** Earlier QSOs with exactly this callsign (a `/P` or another prefix counts as another
 *  station), newest first. The server's callsign filter matches the start of a callsign, so
 *  longer callsigns are dropped here. */
export function pastContacts(qsos: readonly Qso[], call: string): Qso[] {
  const want = call.trim().toUpperCase();
  return qsos
    .filter((q) => (q.callsign ?? "").toUpperCase() === want)
    .sort((a, b) => `${b.qso_date} ${b.time_on}`.localeCompare(`${a.qso_date} ${a.time_on}`));
}

/** The station's details as the log last recorded them: for each field, the newest QSO that
 *  has it. For filling in the form when QRZ.com can't be asked or doesn't know the station. */
export function detailsFromLog(contacts: readonly Qso[]): Partial<ContactFields> {
  const out: Partial<ContactFields> = {};
  for (const key of ["name", "qth", "grid", "country"] as const) {
    const found = contacts.find((q) => (q[key] ?? "").toString().trim());
    if (found) out[key] = String(found[key]).trim();
  }
  return out;
}

/** Fills the empty fields from the log, and notes them as filled for the operator (so a
 *  later QRZ.com answer may replace them). Fields the operator typed are never touched. */
export function fillFromLog(
  fields: ContactFields,
  filled: Partial<ContactFields>,
  fromLog: Partial<ContactFields>,
): { fields: ContactFields; filled: Partial<ContactFields> } {
  const next = { ...fields };
  const nowFilled = { ...filled };
  for (const key of ["name", "qth", "grid", "country"] as const) {
    const value = fromLog[key];
    if (value && !next[key].trim()) {
      next[key] = value;
      nowFilled[key] = value;
    }
  }
  return { fields: next, filled: nowFilled };
}

/** Which services have confirmed a QSO: LoTW, a paper card, eQSL, QRZ.com. */
export function confirmedBy(q: Qso): string[] {
  const yes = (v: string | null | undefined) => v === "Y" || v === "V";
  const out: string[] = [];
  if (yes(q.lotw_qsl_rcvd)) out.push("LoTW");
  if (yes(q.qsl_rcvd)) out.push("Card");
  if (yes(q.eqsl_qsl_rcvd)) out.push("eQSL");
  const extra = (q.extra_fields ?? {}) as Record<string, unknown>;
  if (extra.APP_QRZLOG_STATUS === "C") out.push("QRZ");
  return out;
}

/** An earlier QSO on the same band and mode today: logging again would be a duplicate. */
export function isDupe(contacts: readonly Qso[], band: string, mode: string, today: string): boolean {
  return contacts.some(
    (q) => q.qso_date === today && (q.band ?? "") === band && (q.mode ?? "").toUpperCase() === mode.toUpperCase(),
  );
}
