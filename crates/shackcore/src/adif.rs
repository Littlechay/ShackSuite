//! ADIF (`.adi`) reading and writing.
//!
//! One table, [`FIELDS`], maps ADIF field names to [`QsoData`] fields. Both directions use
//! it, so the two cannot drift apart. Import is lenient (a bad optional field is dropped
//! with a warning); a record that lacks what a QSO needs is reported as invalid.
//!
//! Notes on interpretation:
//! - Field lengths are read as bytes, but if that doesn't land on the next tag they are
//!   tried as characters (QRZ and others count characters). Data that isn't valid UTF-8 is
//!   read as Windows-1252.
//! - Import is lossless: any field the program doesn't use yet (and any value that fails
//!   validation) is kept exactly as written in `extra_fields` and written back on export.
//!   Only file-level header fields (`ADIF_VER`, `PROGRAMID` and the like) are dropped.
//! - `CONTEST_ID` is not mapped: contests link to a `contests` row, which an ADIF file
//!   cannot identify, so it is kept in `extra_fields` like any other.
//! - Shack Suite's own values travel in `APP_SHACKSUITE_*` fields so an export re-imports
//!   without losing them.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Number, Value};
use utoipa::ToSchema;

use crate::qso::{Qso, QsoData};
use crate::validate::{self, Strictness};

/// The ADIF specification version written in export headers.
pub const ADIF_VERSION: &str = "3.1.4";

/// Name of the app-defined field carrying the record creation time.
const CREATED_AT_FIELD: &str = "APP_SHACKSUITE_CREATED_AT";
/// Name of the app-defined field carrying the record's last change time.
const UPDATED_AT_FIELD: &str = "APP_SHACKSUITE_UPDATED_AT";

/// How a field's value is represented in ADIF compared with the API.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Text,
    /// `YYYYMMDD` in ADIF, `YYYY-MM-DD` in the API.
    Date,
    /// `HHMM` or `HHMMSS` in ADIF, `HH:MM:SS` in the API.
    Time,
    Integer,
    Number,
}

use Kind::{Date, Integer, Number as Num, Text, Time};

/// ADIF field name, `QsoData` field name, and value kind.
const FIELDS: &[(&str, &str, Kind)] = &[
    ("CALL", "callsign", Text),
    ("BAND", "band", Text),
    ("FREQ", "freq", Num),
    ("MODE", "mode", Text),
    ("SUBMODE", "submode", Text),
    ("QSO_DATE", "qso_date", Date),
    ("TIME_ON", "time_on", Time),
    ("TIME_OFF", "time_off", Time),
    ("RST_SENT", "rst_sent", Text),
    ("RST_RCVD", "rst_rcvd", Text),
    ("TX_PWR", "tx_power", Num),
    ("OPERATOR", "operator_callsign", Text),
    ("STATION_CALLSIGN", "station_callsign", Text),
    ("MY_GRIDSQUARE", "my_gridsquare", Text),
    ("MY_STATE", "my_state", Text),
    ("MY_COUNTRY", "my_country", Text),
    ("NAME", "name", Text),
    ("QTH", "qth", Text),
    ("GRIDSQUARE", "grid", Text),
    ("COUNTRY", "country", Text),
    ("DXCC", "dxcc", Integer),
    ("CONT", "continent", Text),
    ("STATE", "state", Text),
    ("CNTY", "county", Text),
    ("IOTA", "iota", Text),
    ("SOTA_REF", "sota_ref", Text),
    ("POTA_REF", "pota_ref", Text),
    ("SAT_NAME", "sat_name", Text),
    ("SAT_MODE", "sat_mode", Text),
    ("PROP_MODE", "propagation_mode", Text),
    ("SRX", "srx", Integer),
    ("STX", "stx", Integer),
    ("STX_STRING", "exchange_sent", Text),
    ("SRX_STRING", "exchange_rcvd", Text),
    ("QSL_SENT", "qsl_sent", Text),
    ("QSL_RCVD", "qsl_rcvd", Text),
    ("QSLSDATE", "qsl_sent_date", Date),
    ("QSLRDATE", "qsl_rcvd_date", Date),
    ("QSL_SENT_VIA", "qsl_sent_via", Text),
    ("QSL_RCVD_VIA", "qsl_rcvd_via", Text),
    ("QSL_VIA", "qsl_via", Text),
    ("LOTW_QSL_SENT", "lotw_qsl_sent", Text),
    ("LOTW_QSL_RCVD", "lotw_qsl_rcvd", Text),
    ("LOTW_QSLSDATE", "lotw_sent_date", Date),
    ("LOTW_QSLRDATE", "lotw_rcvd_date", Date),
    ("CLUBLOG_QSO_UPLOAD_STATUS", "clublog_upload_status", Text),
    ("CLUBLOG_QSO_UPLOAD_DATE", "clublog_upload_date", Date),
    ("QRZCOM_QSO_UPLOAD_STATUS", "qrz_upload_status", Text),
    ("QRZCOM_QSO_UPLOAD_DATE", "qrz_upload_date", Date),
    ("EQSL_QSL_SENT", "eqsl_qsl_sent", Text),
    ("EQSL_QSL_RCVD", "eqsl_qsl_rcvd", Text),
    ("EQSL_QSLSDATE", "eqsl_sent_date", Date),
    ("EQSL_QSLRDATE", "eqsl_rcvd_date", Date),
    ("COMMENT", "comment", Text),
    ("NOTES", "notes", Text),
    ("QSO_DATE_OFF", "qso_date_off", Date),
    ("APP_SHACKSUITE_SOURCE", "source", Text),
    ("APP_SHACKSUITE_CLIENT", "created_by_client", Text),
];

/// The `QsoData` fields that have no ADIF mapping (`extra_fields` is handled separately).
pub const UNMAPPED_FIELDS: &[&str] = &["contest_id", "extra_fields"];

/// Fields that describe the file rather than a QSO. They are dropped on import.
fn is_header_field(name: &str) -> bool {
    matches!(
        name,
        "ADIF_VER" | "PROGRAMID" | "PROGRAMVERSION" | "CREATED_TIMESTAMP" | "EOF"
    ) || (name.starts_with("USERDEF") && name[7..].chars().all(|c| c.is_ascii_digit()))
}

/// One ADIF record: upper-case field names to values.
pub type AdifRecord = HashMap<String, String>;

/// The result of parsing an ADIF file.
#[derive(Debug, Default)]
pub struct ParsedAdif {
    /// Complete records, in file order.
    pub records: Vec<AdifRecord>,
    /// True if the file ended part-way through a record (that record is not included).
    pub incomplete_final_record: bool,
}

/// Windows-1252 characters for the bytes 0x80 to 0x9F (the rest of Latin-1 matches Unicode).
const CP1252_HIGH: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

/// Decodes field data as UTF-8, or as Windows-1252 if it isn't valid UTF-8 (files from older
/// Windows programs; the files seen in practice mix both).
fn decode(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| {
        bytes
            .iter()
            .map(|&b| match b {
                0x80..=0x9F => CP1252_HIGH[usize::from(b - 0x80)],
                _ => char::from(b),
            })
            .collect()
    })
}

/// True if what follows `end` is the next tag (or the end of the file), which is how a
/// correctly measured field is followed.
fn field_ends_cleanly(data: &[u8], end: usize) -> bool {
    data.get(end..).is_some_and(|rest| {
        rest.iter()
            .find(|b| !b.is_ascii_whitespace())
            .is_none_or(|&b| b == b'<')
    })
}

/// The offset after `chars` UTF-8 characters starting at `start`, if the data allows.
fn utf8_chars_end(data: &[u8], start: usize, chars: usize) -> Option<usize> {
    let mut pos = start;
    for _ in 0..chars {
        let width = match *data.get(pos)? {
            0x00..=0x7F => 1,
            0xC0..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xF7 => 4,
            _ => return None,
        };
        pos += width;
    }
    (pos <= data.len()).then_some(pos)
}

/// Finds where a field's data ends. The ADIF length counts bytes, but many programs (QRZ
/// among them) count characters, which differ for accented or non-Latin text. Bytes are
/// tried first; if that doesn't land on the next tag, characters are tried.
fn field_end(data: &[u8], start: usize, len: usize) -> Option<usize> {
    let by_bytes = start.saturating_add(len);
    if by_bytes <= data.len() && field_ends_cleanly(data, by_bytes) {
        return Some(by_bytes);
    }
    if let Some(by_chars) =
        utf8_chars_end(data, start, len).filter(|&e| field_ends_cleanly(data, e))
    {
        return Some(by_chars);
    }
    (by_bytes <= data.len()).then_some(by_bytes)
}

/// Whether only white space comes before the next tag (or the end of the file).
fn is_marker(rest: &[u8]) -> bool {
    rest.iter()
        .take_while(|&&b| b != b'<')
        .all(u8::is_ascii_whitespace)
}

/// Splits an ADIF file into records. The header (everything up to `<EOH>`) is discarded.
pub fn parse(data: &[u8]) -> Result<ParsedAdif, String> {
    let mut records = Vec::new();
    let mut current = AdifRecord::new();
    let mut incomplete = false;
    let mut pos = 0;

    while let Some(offset) = data[pos..].iter().position(|&b| b == b'<') {
        let start = pos + offset;
        let Some(end_offset) = data[start..].iter().position(|&b| b == b'>') else {
            return Err(format!("unterminated tag at byte {start}"));
        };
        let end = start + end_offset;
        let tag = decode(&data[start + 1..end]);
        let mut parts = tag.split(':');
        let name = parts.next().unwrap_or("").trim().to_ascii_uppercase();
        pos = end + 1;

        match name.as_str() {
            "EOH" => current.clear(),
            "EOR" => {
                if !current.is_empty() {
                    records.push(std::mem::take(&mut current));
                }
            }
            // A bare tag with nothing but white space after it is a marker, not a field:
            // LoTW ends its reports with `<APP_LoTW_EOF>`, for one. Skip it. A bare tag
            // followed by data (`<CALL>G4ABC`) is still an error, as the data has no length.
            _ if !tag.contains(':') && is_marker(&data[pos..]) => {}
            _ => {
                let len: usize = parts
                    .next()
                    .and_then(|l| l.trim().parse().ok())
                    .ok_or_else(|| format!("field '{name}' at byte {start} has no valid length"))?;
                let Some(value_end) = field_end(data, pos, len) else {
                    incomplete = true;
                    break;
                };
                current.insert(name, decode(&data[pos..value_end]));
                pos = value_end;
            }
        }
    }

    Ok(ParsedAdif {
        records,
        incomplete_final_record: incomplete || !current.is_empty(),
    })
}

/// A record converted to a QSO, ready to store.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedQso {
    /// The normalised QSO content.
    pub data: QsoData,
    /// Creation time carried in the file by a Shack Suite export, if any.
    pub created_at: Option<String>,
    /// Last-change time carried in the file by a Shack Suite export, if any.
    pub updated_at: Option<String>,
    /// Problems that did not stop the record being imported.
    pub warnings: Vec<String>,
    /// Names of fields the program doesn't use yet, kept as-is in `extra_fields`.
    pub preserved_fields: Vec<String>,
}

fn convert(kind: Kind, raw: &str) -> Result<Value, String> {
    let raw = raw.trim();
    match kind {
        Kind::Text => Ok(Value::String(raw.to_owned())),
        Kind::Date => {
            if raw.len() == 8 && raw.bytes().all(|b| b.is_ascii_digit()) {
                Ok(Value::String(format!(
                    "{}-{}-{}",
                    &raw[0..4],
                    &raw[4..6],
                    &raw[6..8]
                )))
            } else {
                Err(format!("'{raw}' is not a YYYYMMDD date"))
            }
        }
        Kind::Time => {
            if matches!(raw.len(), 4 | 6) && raw.bytes().all(|b| b.is_ascii_digit()) {
                let mut s = format!("{}:{}", &raw[0..2], &raw[2..4]);
                if raw.len() == 6 {
                    s.push(':');
                    s.push_str(&raw[4..6]);
                }
                Ok(Value::String(s))
            } else {
                Err(format!("'{raw}' is not an HHMM or HHMMSS time"))
            }
        }
        Kind::Integer => raw
            .parse::<i64>()
            .map(Value::from)
            .map_err(|_| format!("'{raw}' is not a whole number")),
        Kind::Number => raw
            .parse::<f64>()
            .ok()
            .and_then(Number::from_f64)
            .map(Value::Number)
            .ok_or_else(|| format!("'{raw}' is not a number")),
    }
}

/// Converts a parsed record to a QSO, or returns why it can't be.
pub fn record_to_qso(record: &AdifRecord) -> Result<ImportedQso, Vec<String>> {
    let mut map = Map::new();
    let mut warnings = Vec::new();
    let mut preserved_fields = Vec::new();
    let mut extra: BTreeMap<String, String> = BTreeMap::new();
    let mut mapped: Vec<(&str, &str, String)> = Vec::new();
    let mut created_at = None;
    let mut updated_at = None;

    let mut names: Vec<&String> = record.keys().collect();
    names.sort();
    for name in names {
        let raw = record[name].trim();
        if raw.is_empty() {
            continue;
        }
        if name == CREATED_AT_FIELD || name == UPDATED_AT_FIELD {
            match validate::timestamp(raw) {
                Ok(ts) if name == CREATED_AT_FIELD => created_at = Some(ts),
                Ok(ts) => updated_at = Some(ts),
                Err(msg) => warnings.push(format!("{name} {msg}; field ignored")),
            }
            continue;
        }
        if is_header_field(name) {
            continue;
        }
        let Some((adif, column, kind)) = FIELDS.iter().find(|(adif, _, _)| adif == name) else {
            preserved_fields.push(name.clone());
            extra.insert(name.clone(), raw.to_owned());
            continue;
        };
        match convert(*kind, raw) {
            Ok(value) => {
                map.insert((*column).to_owned(), value);
            }
            Err(msg) => warnings.push(format!("{name}: {msg}; kept as written")),
        }
        mapped.push((adif, column, raw.to_owned()));
    }
    if !extra.is_empty() {
        map.insert(
            "extra_fields".to_owned(),
            serde_json::to_value(&extra).unwrap_or(Value::Null),
        );
    }

    let mut data: QsoData =
        serde_json::from_value(Value::Object(map)).map_err(|e| vec![e.to_string()])?;
    if data.source.is_none() {
        data.source = Some("adif_import".to_owned());
    }
    warnings.extend(data.normalise(Strictness::Lenient).map_err(|mut errors| {
        // Surface conversion warnings alongside the errors; they often explain them.
        errors.extend(warnings.iter().cloned());
        errors
    })?);

    // Keep the original text of any mapped field that didn't survive conversion or
    // validation, so nothing in the file is lost.
    if let Ok(Value::Object(stored)) = serde_json::to_value(&data) {
        for (adif, column, raw) in mapped {
            if stored.get(column).is_none_or(Value::is_null) {
                data.extra_fields
                    .get_or_insert_with(BTreeMap::new)
                    .insert(adif.to_owned(), raw);
            }
        }
    }

    Ok(ImportedQso {
        data,
        created_at,
        updated_at,
        warnings,
        preserved_fields,
    })
}

fn field(name: &str, value: &str) -> String {
    format!("<{name}:{}>{value}", value.len())
}

/// The header block of an export. `created` is `YYYYMMDD HHMMSS` (UTC).
pub fn write_header(program_version: &str, created: &str) -> String {
    let mut out = String::from("Shack Suite ADIF export\n");
    for (name, value) in [
        ("ADIF_VER", ADIF_VERSION),
        ("PROGRAMID", "ShackSuite"),
        ("PROGRAMVERSION", program_version),
        ("CREATED_TIMESTAMP", created),
    ] {
        out.push_str(&field(name, value));
        out.push('\n');
    }
    out.push_str("<EOH>\n\n");
    out
}

/// One record of an export, ending with `<EOR>` and a blank line.
pub fn write_record(qso: &Qso) -> String {
    let Ok(Value::Object(map)) = serde_json::to_value(&qso.data) else {
        return String::new();
    };
    let mut out = String::new();
    for (adif, column, kind) in FIELDS {
        let text = match (map.get(*column), kind) {
            (None | Some(Value::Null), _) => continue,
            (Some(Value::String(s)), Kind::Date) => s.replace('-', ""),
            (Some(Value::String(s)), Kind::Time) => s.replace(':', ""),
            (Some(Value::String(s)), _) => s.clone(),
            (Some(other), _) => other.to_string(),
        };
        out.push_str(&field(adif, &text));
        out.push('\n');
    }
    if let Some(Value::Object(extra)) = map.get("extra_fields") {
        for (name, value) in extra {
            if let Value::String(text) = value {
                out.push_str(&field(name, text));
                out.push('\n');
            }
        }
    }
    out.push_str(&field(CREATED_AT_FIELD, &qso.created_at));
    out.push('\n');
    out.push_str(&field(UPDATED_AT_FIELD, &qso.updated_at));
    out.push_str("\n<EOR>\n\n");
    out
}

/// The most messages kept in an [`ImportReport`].
pub const MAX_REPORT_MESSAGES: usize = 200;

/// Summary of an ADIF import.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ImportReport {
    /// True if this was a preview: nothing was changed.
    pub dry_run: bool,
    /// Complete records found in the file.
    pub total_records: u64,
    /// Records added to the log.
    pub imported: u64,
    /// Records that matched a QSO in the log and changed it (merge and overwrite modes).
    pub updated: u64,
    /// Records that matched a QSO in the log and had nothing new to add.
    pub unchanged: u64,
    /// Records that matched a QSO in the log and were left alone (skip mode).
    pub skipped_duplicates: u64,
    /// Records skipped because they lack required data or are unusable.
    pub invalid: u64,
    /// For updated QSOs, how many had each field filled in or changed.
    pub field_updates: BTreeMap<String, u64>,
    /// Fields the program doesn't use yet, with how many records had each. They are kept
    /// exactly as written and included again when the log is exported.
    pub preserved_fields: BTreeMap<String, u64>,
    /// Details of warnings and invalid records, capped at 200.
    pub messages: Vec<String>,
    /// True if more messages were produced than are listed.
    pub messages_truncated: bool,
    /// True if the file ended part-way through a record.
    pub incomplete_final_record: bool,
}

impl ImportReport {
    /// Adds a message, keeping at most [`MAX_REPORT_MESSAGES`].
    pub fn note(&mut self, message: String) {
        if self.messages.len() < MAX_REPORT_MESSAGES {
            self.messages.push(message);
        } else {
            self.messages_truncated = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "Header text with no tags in it\n<ADIF_VER:5>3.1.4\n<EOH>\n\
        <CALL:5>G4ABC<QSO_DATE:8>20260131<TIME_ON:4>1234<BAND:3>20m<MODE:3>FT8\
        <FREQ:6>14.074<GRIDSQUARE:6>IO91wm<EOR>\n\
        <call:5>DL1XX <qso_date:8:D>20260201<time_on:6>010203<freq:6>7.0405<mode:2>CW<EOR>";

    #[test]
    fn parses_records_and_discards_the_header() {
        let parsed = parse(SAMPLE.as_bytes()).unwrap();
        assert_eq!(parsed.records.len(), 2);
        assert!(!parsed.incomplete_final_record);
        assert_eq!(parsed.records[0]["CALL"], "G4ABC");
        assert_eq!(parsed.records[1]["CALL"], "DL1XX");
        assert!(!parsed.records[0].contains_key("ADIF_VER"));
    }

    #[test]
    fn bare_marker_tags_are_skipped() {
        // LoTW ends its reports like this.
        let parsed = parse(b"<EOH>\n<CALL:4>K3RH<EOR>\n<APP_LoTW_EOF>\n").unwrap();
        assert_eq!(parsed.records.len(), 1);
        assert!(!parsed.incomplete_final_record);
    }

    #[test]
    fn a_field_with_a_broken_length_is_still_an_error() {
        assert!(parse(b"<CALL:x>K3RH<EOR>").is_err());
    }

    #[test]
    fn lengths_count_bytes() {
        let parsed = parse("<NAME:2>é<EOR>".as_bytes()).unwrap();
        assert_eq!(parsed.records[0]["NAME"], "é");
    }

    #[test]
    fn invalid_utf8_is_read_as_windows_1252() {
        let mut data = b"<NAME:1>".to_vec();
        data.push(0xE9);
        data.extend_from_slice(b"<QTH:3>It");
        data.push(0x92);
        data.extend_from_slice(b"<EOR>");
        let record = &parse(&data).unwrap().records[0];
        assert_eq!(record["NAME"], "é");
        assert_eq!(record["QTH"], "It’");
    }

    #[test]
    fn lengths_counted_in_characters_are_detected() {
        // "Éric!" is 5 characters but 6 bytes; 田中 is 2 characters but 6 bytes.
        let adif = "<NAME:5>Éric!<QTH:2>田中<CALL:5>G4ABC<EOR>";
        let record = &parse(adif.as_bytes()).unwrap().records[0];
        assert_eq!(record["NAME"], "Éric!");
        assert_eq!(record["QTH"], "田中");
        assert_eq!(record["CALL"], "G4ABC");
    }

    #[test]
    fn truncated_files_are_flagged_not_fatal() {
        let parsed = parse(b"<CALL:5>G4ABC<EOR><CALL:9>G4A").unwrap();
        assert_eq!(parsed.records.len(), 1);
        assert!(parsed.incomplete_final_record);
    }

    #[test]
    fn malformed_tags_are_errors() {
        assert!(parse(b"<CALL:5").is_err());
        assert!(parse(b"<CALL>G4ABC<EOR>").is_err());
        assert!(parse(b"<CALL:x>G4ABC<EOR>").is_err());
    }

    #[test]
    fn every_field_but_the_unmapped_is_in_the_table_once() {
        let mut mapped: Vec<&str> = FIELDS.iter().map(|(_, column, _)| *column).collect();
        mapped.sort();
        let before = mapped.len();
        mapped.dedup();
        assert_eq!(before, mapped.len(), "a column is mapped twice");

        let mut expected: Vec<String> = QsoData::field_names()
            .into_iter()
            .filter(|f| !UNMAPPED_FIELDS.contains(&f.as_str()))
            .collect();
        expected.sort();
        assert_eq!(mapped, expected);
    }

    #[test]
    fn record_is_converted_and_normalised() {
        let parsed = parse(SAMPLE.as_bytes()).unwrap();
        let first = record_to_qso(&parsed.records[0]).unwrap();
        assert_eq!(first.data.qso_date.as_deref(), Some("2026-01-31"));
        assert_eq!(first.data.time_on.as_deref(), Some("12:34:00"));
        assert_eq!(first.data.freq, Some(14.074));
        assert_eq!(first.data.source.as_deref(), Some("adif_import"));
        assert!(first.warnings.is_empty());

        // The second record has a frequency but no band, which is acceptable.
        let second = record_to_qso(&parsed.records[1]).unwrap();
        assert_eq!(second.data.time_on.as_deref(), Some("01:02:03"));
    }

    #[test]
    fn unknown_fields_are_reported_and_bad_fields_dropped_with_a_warning() {
        let mut record = AdifRecord::new();
        for (k, v) in [
            ("CALL", "G4ABC"),
            ("QSO_DATE", "20260131"),
            ("TIME_ON", "1234"),
            ("BAND", "20m"),
            ("MODE", "SSB"),
            ("GRIDSQUARE", "nonsense"),
            ("TX_PWR", "lots"),
            ("MY_UNKNOWN", "x"),
        ] {
            record.insert(k.to_owned(), v.to_owned());
        }
        let imported = record_to_qso(&record).unwrap();
        assert_eq!(imported.preserved_fields, vec!["MY_UNKNOWN"]);
        assert_eq!(imported.warnings.len(), 2);
        assert_eq!(imported.data.grid, None);
        // Nothing is lost: the unusable values are kept as written.
        let extra = imported.data.extra_fields.unwrap();
        assert_eq!(extra["MY_UNKNOWN"], "x");
        assert_eq!(extra["GRIDSQUARE"], "nonsense");
        assert_eq!(extra["TX_PWR"], "lots");
    }

    #[test]
    fn header_fields_are_dropped_and_other_fields_preserved_through_a_round_trip() {
        let adif = "<CALL:5>G4ABC<QSO_DATE:8>20260131<TIME_ON:4>1234<BAND:3>20m<MODE:3>FT8\
            <PROGRAMID:4>Test<ADIF_VER:5>3.1.4<CONT:2>OC<QSO_DATE_OFF:8>20260201\
            <COMMENT:12>line1\r\nline2<CQZ:2>14<APP_LOTW_RXQSL:1>Y<EOR>";
        let parsed = parse(adif.as_bytes()).unwrap();
        let imported = record_to_qso(&parsed.records[0]).unwrap();
        assert!(imported.warnings.is_empty(), "{:?}", imported.warnings);
        assert_eq!(imported.data.continent.as_deref(), Some("OC"));
        assert_eq!(imported.data.qso_date_off.as_deref(), Some("2026-02-01"));
        assert_eq!(imported.data.comment.as_deref(), Some("line1\r\nline2"));
        assert_eq!(imported.preserved_fields, vec!["APP_LOTW_RXQSL", "CQZ"]);

        let qso = Qso {
            id: 1,
            data: imported.data,
            created_at: "2026-01-31T12:40:00.123Z".into(),
            updated_at: "2026-01-31T12:41:00.456Z".into(),
        };
        let text = write_record(&qso);
        assert!(text.contains("<CQZ:2>14"));
        assert!(text.contains("<APP_LOTW_RXQSL:1>Y"));
        assert!(!text.contains("PROGRAMID"));
        let again = record_to_qso(&parse(text.as_bytes()).unwrap().records[0]).unwrap();
        assert_eq!(again.data, qso.data);
    }

    #[test]
    fn a_record_without_a_callsign_is_invalid() {
        let mut record = AdifRecord::new();
        record.insert("QSO_DATE".into(), "20260131".into());
        assert!(record_to_qso(&record).is_err());
    }

    #[test]
    fn written_records_read_back_identically() {
        let mut data = QsoData {
            callsign: Some("G4ABC".into()),
            band: Some("20m".into()),
            freq: Some(14.074),
            mode: Some("FT8".into()),
            qso_date: Some("2026-01-31".into()),
            time_on: Some("12:34:56".into()),
            dxcc: Some(223),
            tx_power: Some(5.0),
            lotw_rcvd_date: Some("2026-02-02".into()),
            source: Some("manual".into()),
            ..QsoData::default()
        };
        data.normalise(Strictness::Strict).unwrap();
        let qso = Qso {
            id: 1,
            data: data.clone(),
            created_at: "2026-01-31T12:40:00.123Z".into(),
            updated_at: "2026-01-31T12:41:00.456Z".into(),
        };

        let text = format!(
            "{}{}",
            write_header("0.1.0", "20260131 124000"),
            write_record(&qso)
        );
        let parsed = parse(text.as_bytes()).unwrap();
        assert_eq!(parsed.records.len(), 1);
        let back = record_to_qso(&parsed.records[0]).unwrap();
        assert_eq!(back.data, data);
        assert_eq!(back.created_at.as_deref(), Some("2026-01-31T12:40:00.123Z"));
        assert_eq!(back.updated_at.as_deref(), Some("2026-01-31T12:41:00.456Z"));
        assert!(back.preserved_fields.is_empty());
        assert!(text.contains("<QSO_DATE:8>20260131"));
        assert!(text.contains("<TIME_ON:6>123456"));
    }

    #[test]
    fn the_report_caps_its_messages() {
        let mut report = ImportReport::default();
        for i in 0..MAX_REPORT_MESSAGES + 5 {
            report.note(format!("m{i}"));
        }
        assert_eq!(report.messages.len(), MAX_REPORT_MESSAGES);
        assert!(report.messages_truncated);
    }
}
