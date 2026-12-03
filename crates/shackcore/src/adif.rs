//! ADIF (`.adi`) reading and writing.
//!
//! One table, [`FIELDS`], maps ADIF field names to [`QsoData`] fields. Both directions use
//! it, so the two cannot drift apart. Import is lenient (a bad optional field is dropped
//! with a warning); a record that lacks what a QSO needs is reported as invalid.
//!
//! Notes on interpretation:
//! - Field lengths are counted in bytes. Data that isn't valid UTF-8 is read as Latin-1.
//! - `CONTEST_ID` is not mapped: contests link to a `contests` row, which an ADIF file
//!   cannot identify. `QSO_DATE_OFF` and the `*_INTL` fields are ignored.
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
    ("APP_SHACKSUITE_SOURCE", "source", Text),
    ("APP_SHACKSUITE_CLIENT", "created_by_client", Text),
];

/// The `QsoData` fields that have no ADIF mapping.
pub const UNMAPPED_FIELDS: &[&str] = &["contest_id"];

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

fn decode(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| bytes.iter().map(|&b| b as char).collect())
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
            _ => {
                let len: usize = parts
                    .next()
                    .and_then(|l| l.trim().parse().ok())
                    .ok_or_else(|| format!("field '{name}' at byte {start} has no valid length"))?;
                let Some(value) = data.get(pos..pos.saturating_add(len)) else {
                    incomplete = true;
                    break;
                };
                current.insert(name, decode(value));
                pos += len;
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
    /// Names of fields in the record that were not understood.
    pub ignored_fields: Vec<String>,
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
    let mut ignored_fields = Vec::new();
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
        let Some((_, column, kind)) = FIELDS.iter().find(|(adif, _, _)| adif == name) else {
            ignored_fields.push(name.clone());
            continue;
        };
        match convert(*kind, raw) {
            Ok(value) => {
                map.insert((*column).to_owned(), value);
            }
            Err(msg) => warnings.push(format!("{name}: {msg}; field ignored")),
        }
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

    Ok(ImportedQso {
        data,
        created_at,
        updated_at,
        warnings,
        ignored_fields,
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
    /// Complete records found in the file.
    pub total_records: u64,
    /// Records added to the log.
    pub imported: u64,
    /// Records skipped because the log already holds the same QSO.
    pub skipped_duplicates: u64,
    /// Records skipped because they lack required data or are unusable.
    pub invalid: u64,
    /// Fields that weren't understood, with how many records had each.
    pub ignored_fields: BTreeMap<String, u64>,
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
    fn lengths_count_bytes() {
        let parsed = parse("<NAME:2>é<EOR>".as_bytes()).unwrap();
        assert_eq!(parsed.records[0]["NAME"], "é");
    }

    #[test]
    fn invalid_utf8_is_read_as_latin1() {
        let mut data = b"<NAME:1>".to_vec();
        data.push(0xE9);
        data.extend_from_slice(b"<EOR>");
        assert_eq!(parse(&data).unwrap().records[0]["NAME"], "é");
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
        assert_eq!(imported.ignored_fields, vec!["MY_UNKNOWN"]);
        assert_eq!(imported.warnings.len(), 2);
        assert_eq!(imported.data.grid, None);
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
        assert!(back.ignored_fields.is_empty());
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
