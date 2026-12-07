//! The QSO record as exchanged over the API.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::geo::Position;
use crate::validate::{self, Checker, Strictness};

/// The most ADIF fields kept in `extra_fields` for one QSO.
const MAX_EXTRA_FIELDS: usize = 500;

/// The editable content of a QSO: everything except the id and the server-managed
/// timestamps. Every field is optional on the wire; [`QsoData::normalise`] enforces the
/// fields a QSO must have.
///
/// Conventions: dates are `YYYY-MM-DD` and times `HH:MM:SS`, both UTC; `freq` is in MHz;
/// `tx_power` is in watts; status fields hold ADIF single-letter codes (`Y`, `N`, `R`, `Q`...).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct QsoData {
    /// The worked station's callsign. Required.
    pub callsign: Option<String>,
    /// Band, e.g. `20m`. Either `band` or `freq` is required.
    pub band: Option<String>,
    /// Frequency in MHz.
    pub freq: Option<f64>,
    /// Mode, e.g. `SSB`, `FT8`. Required.
    pub mode: Option<String>,
    /// Submode, e.g. `USB`.
    pub submode: Option<String>,
    /// QSO start date (UTC). Required.
    pub qso_date: Option<String>,
    /// QSO start time (UTC). Required.
    pub time_on: Option<String>,
    /// QSO end time (UTC).
    pub time_off: Option<String>,
    /// Signal report sent.
    pub rst_sent: Option<String>,
    /// Signal report received.
    pub rst_rcvd: Option<String>,
    /// Transmit power in watts.
    pub tx_power: Option<f64>,
    /// Callsign of the operator, if different from the station callsign.
    pub operator_callsign: Option<String>,
    /// Callsign used on air.
    pub station_callsign: Option<String>,
    /// Own grid square for this QSO.
    pub my_gridsquare: Option<String>,
    /// Own state or province.
    pub my_state: Option<String>,
    /// Own country.
    pub my_country: Option<String>,
    /// Name of the worked operator.
    pub name: Option<String>,
    /// Worked station's QTH.
    pub qth: Option<String>,
    /// Worked station's grid square.
    pub grid: Option<String>,
    /// Worked station's country.
    pub country: Option<String>,
    /// DXCC entity number.
    pub dxcc: Option<i64>,
    /// Continent code.
    pub continent: Option<String>,
    /// State or province.
    pub state: Option<String>,
    /// County.
    pub county: Option<String>,
    /// IOTA reference.
    pub iota: Option<String>,
    /// SOTA reference.
    pub sota_ref: Option<String>,
    /// POTA reference.
    pub pota_ref: Option<String>,
    /// Satellite name.
    pub sat_name: Option<String>,
    /// Satellite mode.
    pub sat_mode: Option<String>,
    /// Propagation mode, e.g. `SAT`, `EME`.
    pub propagation_mode: Option<String>,
    /// Contest instance this QSO belongs to (a `contests` row id).
    pub contest_id: Option<i64>,
    /// Serial number received.
    pub srx: Option<i64>,
    /// Serial number sent.
    pub stx: Option<i64>,
    /// Contest exchange sent.
    pub exchange_sent: Option<String>,
    /// Contest exchange received.
    pub exchange_rcvd: Option<String>,
    /// Paper QSL sent status.
    pub qsl_sent: Option<String>,
    /// Paper QSL received status.
    pub qsl_rcvd: Option<String>,
    /// Paper QSL sent date.
    pub qsl_sent_date: Option<String>,
    /// Paper QSL received date.
    pub qsl_rcvd_date: Option<String>,
    /// How the paper QSL was (or is to be) sent: `B` bureau, `D` direct, `E` electronic,
    /// `M` via the manager.
    pub qsl_sent_via: Option<String>,
    /// How the paper QSL arrived: `B`, `D`, `E` or `M`.
    pub qsl_rcvd_via: Option<String>,
    /// The QSL route or manager, such as `M0OXO` or `direct only`.
    pub qsl_via: Option<String>,
    /// LoTW sent status.
    pub lotw_qsl_sent: Option<String>,
    /// LoTW received status.
    pub lotw_qsl_rcvd: Option<String>,
    /// LoTW sent date.
    pub lotw_sent_date: Option<String>,
    /// LoTW received date.
    pub lotw_rcvd_date: Option<String>,
    /// Club Log upload status.
    pub clublog_upload_status: Option<String>,
    /// Club Log upload date.
    pub clublog_upload_date: Option<String>,
    /// QRZ.com upload status.
    pub qrz_upload_status: Option<String>,
    /// QRZ.com upload date.
    pub qrz_upload_date: Option<String>,
    /// eQSL sent status.
    pub eqsl_qsl_sent: Option<String>,
    /// eQSL received status.
    pub eqsl_qsl_rcvd: Option<String>,
    /// eQSL sent date.
    pub eqsl_sent_date: Option<String>,
    /// eQSL received date.
    pub eqsl_rcvd_date: Option<String>,
    /// Free-text comment.
    pub comment: Option<String>,
    /// Private notes.
    pub notes: Option<String>,
    /// QSO end date (UTC), if different from the start date.
    pub qso_date_off: Option<String>,
    /// ADIF fields this program doesn't use yet, kept exactly as imported (name to value)
    /// and written back on export, so importing a log loses nothing.
    pub extra_fields: Option<BTreeMap<String, String>>,
    /// How the record was created (`manual`, `adif_import`, ...). Defaults to `manual`.
    pub source: Option<String>,
    /// Which client created the record.
    pub created_by_client: Option<String>,
}

impl QsoData {
    /// Parses JSON, rejecting unknown fields.
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        serde_json::from_slice(bytes).map_err(|e| e.to_string())
    }

    /// The names of all fields, in declaration order. These are also the `qsos` table column
    /// names (a test keeps the two in step).
    pub fn field_names() -> Vec<String> {
        match serde_json::to_value(Self::default()) {
            Ok(serde_json::Value::Object(map)) => map.keys().cloned().collect(),
            _ => Vec::new(),
        }
    }

    /// Validates and normalises the record in place.
    ///
    /// Required fields (callsign, mode, date, time and band or frequency) always produce an
    /// error when missing. Other invalid fields are an error when `Strict` and are dropped
    /// with a warning when `Lenient`. Returns the warnings, or all the errors.
    pub fn normalise(&mut self, strictness: Strictness) -> Result<Vec<String>, Vec<String>> {
        let mut c = Checker::new(strictness);

        c.required_str("callsign", &mut self.callsign, validate::callsign);
        c.required_str("mode", &mut self.mode, validate::mode);
        c.required_str("qso_date", &mut self.qso_date, validate::date);
        c.required_str("time_on", &mut self.time_on, validate::time);
        c.opt_str("band", &mut self.band, validate::band);
        c.opt_f64("freq", &mut self.freq, validate::freq_mhz);
        if self.band.is_none() && self.freq.is_none() {
            c.error("band or freq is required");
        }
        c.opt_str("submode", &mut self.submode, validate::mode);
        c.opt_str("time_off", &mut self.time_off, validate::time);
        c.opt_str("rst_sent", &mut self.rst_sent, validate::text);
        c.opt_str("rst_rcvd", &mut self.rst_rcvd, validate::text);
        c.opt_f64("tx_power", &mut self.tx_power, validate::power_watts);

        c.opt_str(
            "operator_callsign",
            &mut self.operator_callsign,
            validate::callsign,
        );
        c.opt_str(
            "station_callsign",
            &mut self.station_callsign,
            validate::callsign,
        );
        c.opt_str("my_gridsquare", &mut self.my_gridsquare, validate::grid);
        c.opt_str("my_state", &mut self.my_state, validate::upper_text);
        c.opt_str("my_country", &mut self.my_country, validate::text);

        c.opt_str("name", &mut self.name, validate::text);
        c.opt_str("qth", &mut self.qth, validate::text);
        c.opt_str("grid", &mut self.grid, validate::grid);
        c.opt_str("country", &mut self.country, validate::text);
        c.opt_i64("dxcc", &mut self.dxcc, validate::dxcc);
        c.opt_str("continent", &mut self.continent, validate::continent);
        c.opt_str("state", &mut self.state, validate::upper_text);
        c.opt_str("county", &mut self.county, validate::text);
        c.opt_str("iota", &mut self.iota, validate::upper_text);
        c.opt_str("sota_ref", &mut self.sota_ref, validate::upper_text);
        c.opt_str("pota_ref", &mut self.pota_ref, validate::upper_text);

        c.opt_str("sat_name", &mut self.sat_name, validate::upper_text);
        c.opt_str("sat_mode", &mut self.sat_mode, validate::text);
        c.opt_str(
            "propagation_mode",
            &mut self.propagation_mode,
            validate::mode,
        );

        c.opt_i64("contest_id", &mut self.contest_id, validate::row_id);
        c.opt_i64("srx", &mut self.srx, validate::serial);
        c.opt_i64("stx", &mut self.stx, validate::serial);
        c.opt_str("exchange_sent", &mut self.exchange_sent, validate::text);
        c.opt_str("exchange_rcvd", &mut self.exchange_rcvd, validate::text);

        let statuses: [(&str, &mut Option<String>); 8] = [
            ("qsl_sent", &mut self.qsl_sent),
            ("qsl_rcvd", &mut self.qsl_rcvd),
            ("lotw_qsl_sent", &mut self.lotw_qsl_sent),
            ("lotw_qsl_rcvd", &mut self.lotw_qsl_rcvd),
            ("clublog_upload_status", &mut self.clublog_upload_status),
            ("qrz_upload_status", &mut self.qrz_upload_status),
            ("eqsl_qsl_sent", &mut self.eqsl_qsl_sent),
            ("eqsl_qsl_rcvd", &mut self.eqsl_qsl_rcvd),
        ];
        for (name, value) in statuses {
            c.opt_str(name, value, validate::status);
        }

        let dates: [(&str, &mut Option<String>); 8] = [
            ("qsl_sent_date", &mut self.qsl_sent_date),
            ("qsl_rcvd_date", &mut self.qsl_rcvd_date),
            ("lotw_sent_date", &mut self.lotw_sent_date),
            ("lotw_rcvd_date", &mut self.lotw_rcvd_date),
            ("clublog_upload_date", &mut self.clublog_upload_date),
            ("qrz_upload_date", &mut self.qrz_upload_date),
            ("eqsl_sent_date", &mut self.eqsl_sent_date),
            ("eqsl_rcvd_date", &mut self.eqsl_rcvd_date),
        ];
        for (name, value) in dates {
            c.opt_str(name, value, validate::date);
        }

        c.opt_str("qsl_sent_via", &mut self.qsl_sent_via, validate::qsl_route);
        c.opt_str("qsl_rcvd_via", &mut self.qsl_rcvd_via, validate::qsl_route);
        c.opt_str("qsl_via", &mut self.qsl_via, validate::text);

        c.opt_str("comment", &mut self.comment, validate::long_text);
        c.opt_str("notes", &mut self.notes, validate::long_text);
        c.opt_str("qso_date_off", &mut self.qso_date_off, validate::date);
        if let Some(extra) = self.extra_fields.take() {
            let mut kept = BTreeMap::new();
            for (name, value) in extra {
                if kept.len() >= MAX_EXTRA_FIELDS {
                    c.problem("extra_fields", "has too many entries");
                    break;
                }
                let checked = validate::adif_field_name(&name)
                    .and_then(|n| validate::long_text(&value).map(|v| (n, v)));
                match checked {
                    Ok((n, v)) if !v.is_empty() => {
                        kept.insert(n, v);
                    }
                    Ok(_) => {}
                    Err(msg) => c.problem(&format!("extra_fields.{name}"), &msg),
                }
            }
            if !kept.is_empty() {
                self.extra_fields = Some(kept);
            }
        }

        c.opt_str("source", &mut self.source, validate::token);
        c.opt_str(
            "created_by_client",
            &mut self.created_by_client,
            validate::token,
        );

        c.finish()
    }
}

/// A stored QSO: its content plus the server-assigned id and timestamps (UTC).
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Qso {
    /// Server-assigned id.
    pub id: i64,
    /// The QSO content.
    #[serde(flatten)]
    pub data: QsoData,
    /// When the record was created, `YYYY-MM-DDTHH:MM:SS.sssZ`.
    pub created_at: String,
    /// When the record was last changed.
    pub updated_at: String,
}

/// One page of QSOs, newest first.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct QsoList {
    /// How many QSOs match the filter (the whole log when there is no filter).
    pub total: i64,
    /// How many QSOs the log holds in all.
    #[serde(default)]
    pub log_total: i64,
    /// Page size used.
    pub limit: i64,
    /// Number of QSOs skipped.
    pub offset: i64,
    /// The QSOs in this page.
    pub items: Vec<Qso>,
}

/// A value and how many QSOs have it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Count {
    pub key: String,
    pub count: i64,
}

/// Totals for the QSOs a filter selects: how a day's run, a contest or the whole log adds up.
#[derive(Debug, Clone, Default, PartialEq, Serialize, ToSchema)]
pub struct LogSummary {
    pub qsos: i64,
    /// Different callsigns.
    pub callsigns: i64,
    /// Different countries, as logged.
    pub countries: i64,
    /// QSOs confirmed by a source that counts.
    pub confirmed: i64,
    /// Days with at least one QSO.
    pub days: i64,
    /// The first and last QSO dates, `YYYY-MM-DD`.
    pub first_date: Option<String>,
    pub last_date: Option<String>,
    /// QSOs per band, most first.
    pub bands: Vec<Count>,
    /// QSOs per mode (the submode when there is one), most first.
    pub modes: Vec<Count>,
    /// QSOs per day, newest first, for the 60 most recent days with QSOs.
    pub by_day: Vec<Count>,
}

/// Fields of one QSO to change in a batch, or (in a reply) what they were before.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct QsoChange {
    pub id: i64,
    /// Field name to new value; `null` clears the field. Only confirmation fields
    /// (see [`BATCH_FIELDS`]) can be changed this way.
    #[schema(value_type = Object)]
    pub changes: serde_json::Map<String, serde_json::Value>,
}

/// A batch of changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct QsoBatch {
    pub items: Vec<QsoChange>,
}

/// What a batch did. `previous` holds the changed fields as they were, so sending it back as
/// a batch undoes it.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct QsoBatchResult {
    pub updated: i64,
    pub previous: Vec<QsoChange>,
}

/// The fields a batch may change: confirmations and how they travel.
pub const BATCH_FIELDS: &[&str] = &[
    "qsl_sent",
    "qsl_rcvd",
    "qsl_sent_date",
    "qsl_rcvd_date",
    "qsl_sent_via",
    "qsl_rcvd_via",
    "qsl_via",
    "lotw_qsl_sent",
    "lotw_qsl_rcvd",
    "lotw_sent_date",
    "lotw_rcvd_date",
    "eqsl_qsl_sent",
    "eqsl_qsl_rcvd",
    "eqsl_sent_date",
    "eqsl_rcvd_date",
];

/// A station in the log: every QSO with one callsign, summarised, with where the station is.
/// Used to plot the log on a map.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct LoggedStation {
    pub callsign: String,
    /// How many QSOs the log has with the station.
    pub qsos: i64,
    /// The bands worked, in no particular order.
    pub bands: Vec<String>,
    /// The most recent QSO, `YYYY-MM-DD`.
    pub last_date: String,
    /// Whether any of the QSOs is confirmed (QSL card, LoTW or eQSL).
    pub confirmed: bool,
    /// The locator from the most recent QSO that has one.
    pub grid: Option<String>,
    /// The DXCC entity: from `cty.dat` when it is loaded, otherwise as logged.
    pub country: Option<String>,
    /// Where the station is: the locator if known, otherwise the middle of its DXCC entity.
    /// Absent when neither is known.
    pub position: Option<Position>,
}

/// Stations in the log, most recently worked first.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct LoggedStationList {
    /// How many stations match the filter, before the limit.
    pub total: i64,
    pub stations: Vec<LoggedStation>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal() -> QsoData {
        QsoData {
            callsign: Some("g4abc".into()),
            band: Some("20M".into()),
            mode: Some("ft8".into()),
            qso_date: Some("2026-01-31".into()),
            time_on: Some("12:34".into()),
            ..QsoData::default()
        }
    }

    #[test]
    fn minimal_qso_is_normalised() {
        let mut q = minimal();
        q.normalise(Strictness::Strict).unwrap();
        assert_eq!(q.callsign.as_deref(), Some("G4ABC"));
        assert_eq!(q.band.as_deref(), Some("20m"));
        assert_eq!(q.mode.as_deref(), Some("FT8"));
        assert_eq!(q.time_on.as_deref(), Some("12:34:00"));
    }

    #[test]
    fn freq_can_stand_in_for_band() {
        let mut q = minimal();
        q.band = None;
        q.freq = Some(14.074);
        assert!(q.normalise(Strictness::Strict).is_ok());
    }

    #[test]
    fn missing_required_fields_are_all_reported() {
        let mut q = QsoData::default();
        let errors = q.normalise(Strictness::Strict).unwrap_err();
        assert_eq!(errors.len(), 5, "{errors:?}");
    }

    #[test]
    fn strict_rejects_and_lenient_drops_a_bad_optional_field() {
        let mut q = minimal();
        q.grid = Some("zzzz".into());
        assert!(q.clone().normalise(Strictness::Strict).is_err());

        let warnings = q.normalise(Strictness::Lenient).unwrap();
        assert_eq!(warnings.len(), 1);
        assert_eq!(q.grid, None);
    }

    #[test]
    fn status_and_date_fields_are_checked() {
        let mut q = minimal();
        q.lotw_qsl_rcvd = Some("y".into());
        q.lotw_rcvd_date = Some("2026-02-30".into());
        let errors = q.clone().normalise(Strictness::Strict).unwrap_err();
        assert_eq!(errors.len(), 1);
        q.normalise(Strictness::Lenient).unwrap();
        assert_eq!(q.lotw_qsl_rcvd.as_deref(), Some("Y"));
        assert_eq!(q.lotw_rcvd_date, None);
    }

    #[test]
    fn extra_fields_are_checked_individually() {
        let mut q = minimal();
        q.extra_fields = Some(BTreeMap::from([
            ("APP_X_ID".to_owned(), "42".to_owned()),
            ("bad name".to_owned(), "x".to_owned()),
            ("EMPTY".to_owned(), "  ".to_owned()),
        ]));
        assert!(q.clone().normalise(Strictness::Strict).is_err());

        let warnings = q.normalise(Strictness::Lenient).unwrap();
        assert_eq!(warnings.len(), 1);
        let kept = q.extra_fields.unwrap();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept["APP_X_ID"], "42");
    }

    #[test]
    fn unknown_json_fields_are_rejected() {
        assert!(QsoData::from_json(br#"{"callsign":"G4ABC","bogus":1}"#).is_err());
        assert!(QsoData::from_json(br#"{"callsign":"G4ABC"}"#).is_ok());
    }

    #[test]
    fn there_are_60_fields() {
        assert_eq!(QsoData::field_names().len(), 60);
    }

    #[test]
    fn serialised_qso_flattens_its_data() {
        let q = Qso {
            id: 7,
            data: minimal(),
            created_at: "2026-01-31T12:00:00.000Z".into(),
            updated_at: "2026-01-31T12:00:00.000Z".into(),
        };
        let v = serde_json::to_value(&q).unwrap();
        assert_eq!(v["id"], 7);
        assert_eq!(v["callsign"], "g4abc");
        assert_eq!(v["created_at"], "2026-01-31T12:00:00.000Z");
    }
}
