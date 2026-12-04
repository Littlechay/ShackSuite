import type { CallsignInfo } from "./api";
import { isLocator } from "./geo";

/** The contact fields a lookup can fill in on the entry form. */
export interface ContactFields {
  name: string;
  qth: string;
  grid: string;
  country: string;
}

/** What a lookup suggests for each contact field. */
export function lookupFields(info: CallsignInfo): ContactFields {
  return {
    name: info.name ?? "",
    qth: info.qth ?? "",
    grid: info.grid && isLocator(info.grid) ? info.grid : "",
    country: info.country ?? "",
  };
}

/**
 * Fills the entry form from a lookup without overwriting the operator. A field is filled when
 * it is empty, or still holds exactly what an earlier lookup put there (so looking up a
 * different callsign replaces the last one's details). Anything typed by hand stays.
 *
 * Returns the new field values and what this lookup filled in, to pass as `filledBefore` next
 * time.
 */
export function applyLookup(
  current: ContactFields,
  filledBefore: Partial<ContactFields>,
  info: CallsignInfo | null,
): { fields: ContactFields; filled: Partial<ContactFields> } {
  const suggested = info ? lookupFields(info) : { name: "", qth: "", grid: "", country: "" };
  const fields = { ...current };
  const filled: Partial<ContactFields> = {};
  for (const key of ["name", "qth", "grid", "country"] as const) {
    const ours = current[key] === "" || current[key] === filledBefore[key];
    if (!ours) continue;
    fields[key] = suggested[key];
    if (suggested[key] !== "") filled[key] = suggested[key];
  }
  return { fields, filled };
}

/** Whether text is worth looking up: three or more characters, letters, digits and `/`, with
 *  at least one digit (every callsign has one). */
export function lookupWorthy(call: string): boolean {
  const c = call.trim();
  return c.length >= 3 && /^[A-Za-z0-9/]+$/.test(c) && /\d/.test(c) && /[A-Za-z]/.test(c);
}

/** The QSO fields a lookup can bring to a QSO already in the log. */
export type LookupField = "name" | "qth" | "grid" | "state" | "country" | "dxcc" | "iota";

/** How each field is named to the operator. */
export const LOOKUP_FIELD_LABEL: Record<LookupField, string> = {
  name: "Name",
  qth: "QTH",
  grid: "Grid",
  state: "State",
  country: "Country",
  dxcc: "DXCC entity",
  iota: "IOTA",
};

/** One field where QRZ.com has something to offer a logged QSO. */
export interface LookupDifference {
  field: LookupField;
  label: string;
  /** What the log holds, as shown; empty when the log has nothing. */
  log: string;
  /** What QRZ.com has, as shown. */
  qrz: string;
  /** The value to store if QRZ.com's is chosen. */
  value: string | number;
}

/** What a lookup would change on a logged QSO. */
export interface LookupComparison {
  /** Fields the log lacks: filled in without asking. */
  fills: LookupDifference[];
  /** Fields where the log and QRZ.com disagree: the operator chooses. */
  conflicts: LookupDifference[];
}

type LoggedFields = Partial<Record<LookupField, string | number | null | undefined>>;

/** Text as compared: trimmed, single-spaced, case ignored. */
const same = (a: string, b: string) =>
  a.trim().replace(/\s+/g, " ").toLowerCase() === b.trim().replace(/\s+/g, " ").toLowerCase();

/**
 * Compares a logged QSO with a lookup of its callsign. Fields the log leaves empty and QRZ.com
 * has are fills; fields both have but that differ are conflicts. Fields QRZ.com lacks, and
 * fields that match (ignoring case and spacing), are left out.
 */
export function compareWithLookup(qso: LoggedFields, info: CallsignInfo): LookupComparison {
  const offered: Record<LookupField, string | number | null> = {
    name: info.name?.trim() || null,
    qth: info.qth?.trim() || null,
    grid: info.grid && isLocator(info.grid) ? info.grid : null,
    state: info.state?.trim() || null,
    country: info.country?.trim() || null,
    dxcc: info.dxcc ?? null,
    iota: info.iota?.trim() || null,
  };
  const out: LookupComparison = { fills: [], conflicts: [] };
  for (const field of Object.keys(LOOKUP_FIELD_LABEL) as LookupField[]) {
    const value = offered[field];
    if (value === null || value === "") continue;
    const current = qso[field];
    const log = current === null || current === undefined ? "" : String(current);
    const entry = { field, label: LOOKUP_FIELD_LABEL[field], log, qrz: String(value), value };
    if (log.trim() === "") out.fills.push(entry);
    else if (!same(log, String(value))) out.conflicts.push(entry);
  }
  return out;
}

/** The changes to send for a comparison, given which conflicts should take QRZ.com's value. */
export function lookupChanges(
  comparison: LookupComparison,
  useQrz: ReadonlySet<LookupField>,
): Partial<Record<LookupField, string | number>> {
  const changes: Partial<Record<LookupField, string | number>> = {};
  for (const d of comparison.fills) changes[d.field] = d.value;
  for (const d of comparison.conflicts) if (useQrz.has(d.field)) changes[d.field] = d.value;
  return changes;
}
