//! Merging an incoming QSO into one already in the log.
//!
//! This is how data from online logbooks reaches the shack database: an ADIF download from
//! LoTW, QRZ, eQSL or Club Log describes QSOs the log already holds, plus new information
//! about them (confirmations, the other station's name, grid and so on). The same rules will
//! serve the direct service sync described in the data model design.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;

use crate::qso::QsoData;

/// What to do when an imported QSO matches one already in the log.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum ImportMode {
    /// Leave the existing QSO alone.
    Skip,
    /// Fill in fields the existing QSO lacks and apply confirmations (a QSL changing to
    /// received, for instance). Never replaces a value that is already there.
    #[default]
    Merge,
    /// Let the imported values replace existing ones. The identity of the QSO (callsign,
    /// date, time, mode) never changes.
    Overwrite,
}

/// How a field takes part in a merge.
enum Class {
    /// Identifies the QSO or records its origin. Never changed by a merge.
    Fixed,
    /// A QSL, upload or confirmation status letter. The service's word wins, except that a
    /// confirmation is never downgraded by a merge.
    Status,
    /// A date attached to a confirmation or upload. The service's date wins.
    ConfirmationDate,
    /// Anything else: filled when blank, replaced only when overwriting.
    Plain,
}

fn class(field: &str) -> Class {
    match field {
        "callsign" | "qso_date" | "time_on" | "mode" | "source" | "created_by_client"
        | "contest_id" => Class::Fixed,
        "qsl_sent"
        | "qsl_rcvd"
        | "lotw_qsl_sent"
        | "lotw_qsl_rcvd"
        | "clublog_upload_status"
        | "qrz_upload_status"
        | "eqsl_qsl_sent"
        | "eqsl_qsl_rcvd" => Class::Status,
        "qsl_sent_date"
        | "qsl_rcvd_date"
        | "lotw_sent_date"
        | "lotw_rcvd_date"
        | "clublog_upload_date"
        | "qrz_upload_date"
        | "eqsl_sent_date"
        | "eqsl_rcvd_date" => Class::ConfirmationDate,
        _ => Class::Plain,
    }
}

fn is_confirmed(status: &Value) -> bool {
    matches!(status.as_str(), Some("Y" | "V"))
}

/// The outcome of merging.
#[derive(Debug, Clone, PartialEq)]
pub struct MergeResult {
    /// The QSO as it should now be stored.
    pub merged: QsoData,
    /// Names of the fields that changed (`extra_fields` counts as one field).
    pub changed: Vec<String>,
}

/// Merges `incoming` into `existing` according to `mode`.
pub fn merge(existing: &QsoData, incoming: &QsoData, mode: ImportMode) -> MergeResult {
    let unchanged = || MergeResult {
        merged: existing.clone(),
        changed: Vec::new(),
    };
    if mode == ImportMode::Skip {
        return unchanged();
    }
    let (Ok(Value::Object(mut base)), Ok(Value::Object(incoming))) = (
        serde_json::to_value(existing),
        serde_json::to_value(incoming),
    ) else {
        return unchanged();
    };

    let mut changed = Vec::new();
    for (name, new) in incoming {
        if new.is_null() {
            continue;
        }
        if name == "extra_fields" {
            if merge_extra_fields(&mut base, &new, mode) {
                changed.push(name);
            }
            continue;
        }
        let old = base.get(&name).cloned().unwrap_or(Value::Null);
        if old == new {
            continue;
        }
        let take = match class(&name) {
            Class::Fixed => false,
            Class::Plain => old.is_null() || mode == ImportMode::Overwrite,
            Class::ConfirmationDate => true,
            Class::Status => {
                old.is_null()
                    || mode == ImportMode::Overwrite
                    || !(is_confirmed(&old) && !is_confirmed(&new))
            }
        };
        if take {
            base.insert(name.clone(), new);
            changed.push(name);
        }
    }

    match serde_json::from_value(Value::Object(base)) {
        Ok(merged) => MergeResult { merged, changed },
        Err(_) => unchanged(),
    }
}

/// Merges the preserved ADIF fields: new names are added, and existing ones replaced only
/// when overwriting. Returns whether anything changed.
fn merge_extra_fields(
    base: &mut serde_json::Map<String, Value>,
    incoming: &Value,
    mode: ImportMode,
) -> bool {
    let Ok(incoming) = serde_json::from_value::<BTreeMap<String, String>>(incoming.clone()) else {
        return false;
    };
    let mut current: BTreeMap<String, String> = base
        .get("extra_fields")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    let mut changed = false;
    for (key, value) in incoming {
        match current.get(&key) {
            None => {
                current.insert(key, value);
                changed = true;
            }
            Some(old) if *old != value && mode == ImportMode::Overwrite => {
                current.insert(key, value);
                changed = true;
            }
            Some(_) => {}
        }
    }
    if changed {
        base.insert(
            "extra_fields".to_owned(),
            serde_json::to_value(current).unwrap_or(Value::Null),
        );
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn existing() -> QsoData {
        QsoData {
            callsign: Some("G4ABC".into()),
            band: Some("20m".into()),
            mode: Some("FT8".into()),
            qso_date: Some("2026-01-31".into()),
            time_on: Some("12:34:00".into()),
            name: Some("Typed by me".into()),
            source: Some("manual".into()),
            ..QsoData::default()
        }
    }

    #[test]
    fn merge_fills_blanks_but_keeps_existing_values() {
        let incoming = QsoData {
            name: Some("From the service".into()),
            grid: Some("IO91wm".into()),
            country: Some("England".into()),
            ..existing()
        };
        let result = merge(&existing(), &incoming, ImportMode::Merge);
        assert_eq!(result.merged.name.as_deref(), Some("Typed by me"));
        assert_eq!(result.merged.grid.as_deref(), Some("IO91wm"));
        assert_eq!(result.merged.country.as_deref(), Some("England"));
        assert_eq!(result.changed, vec!["country", "grid"]);
    }

    #[test]
    fn overwrite_replaces_values_but_never_the_identity() {
        let incoming = QsoData {
            callsign: Some("G4XYZ".into()),
            mode: Some("SSB".into()),
            qso_date: Some("2026-02-01".into()),
            time_on: Some("01:00:00".into()),
            source: Some("adif_import".into()),
            name: Some("From the service".into()),
            ..existing()
        };
        let result = merge(&existing(), &incoming, ImportMode::Overwrite);
        assert_eq!(result.merged.name.as_deref(), Some("From the service"));
        assert_eq!(result.merged.callsign.as_deref(), Some("G4ABC"));
        assert_eq!(result.merged.mode.as_deref(), Some("FT8"));
        assert_eq!(result.merged.qso_date.as_deref(), Some("2026-01-31"));
        assert_eq!(result.merged.source.as_deref(), Some("manual"));
        assert_eq!(result.changed, vec!["name"]);
    }

    #[test]
    fn skip_changes_nothing() {
        let incoming = QsoData {
            grid: Some("IO91wm".into()),
            ..existing()
        };
        let result = merge(&existing(), &incoming, ImportMode::Skip);
        assert_eq!(result.merged, existing());
        assert!(result.changed.is_empty());
    }

    #[test]
    fn confirmations_are_applied_and_dates_follow_the_service() {
        let mut have = existing();
        have.lotw_qsl_sent = Some("Y".into());
        have.lotw_qsl_rcvd = Some("R".into());
        let mut incoming = existing();
        incoming.lotw_qsl_rcvd = Some("Y".into());
        incoming.lotw_rcvd_date = Some("2026-02-02".into());
        let result = merge(&have, &incoming, ImportMode::Merge);
        assert_eq!(result.merged.lotw_qsl_rcvd.as_deref(), Some("Y"));
        assert_eq!(result.merged.lotw_rcvd_date.as_deref(), Some("2026-02-02"));
        assert_eq!(result.merged.lotw_qsl_sent.as_deref(), Some("Y"));
    }

    #[test]
    fn a_confirmation_is_not_downgraded_by_merging() {
        let mut have = existing();
        have.lotw_qsl_rcvd = Some("Y".into());
        let mut incoming = existing();
        incoming.lotw_qsl_rcvd = Some("R".into());
        let merged = merge(&have, &incoming, ImportMode::Merge);
        assert_eq!(merged.merged.lotw_qsl_rcvd.as_deref(), Some("Y"));
        assert!(merged.changed.is_empty());
        let overwritten = merge(&have, &incoming, ImportMode::Overwrite);
        assert_eq!(overwritten.merged.lotw_qsl_rcvd.as_deref(), Some("R"));
    }

    #[test]
    fn extra_fields_gain_new_names_and_replace_only_when_overwriting() {
        let mut have = existing();
        have.extra_fields = Some(BTreeMap::from([("CQZ".into(), "32".into())]));
        let mut incoming = existing();
        incoming.extra_fields = Some(BTreeMap::from([
            ("CQZ".into(), "33".into()),
            ("ITUZ".into(), "60".into()),
        ]));
        let merged = merge(&have, &incoming, ImportMode::Merge);
        let extra = merged.merged.extra_fields.unwrap();
        assert_eq!(extra["CQZ"], "32");
        assert_eq!(extra["ITUZ"], "60");
        assert_eq!(merged.changed, vec!["extra_fields"]);

        let overwritten = merge(&have, &incoming, ImportMode::Overwrite);
        assert_eq!(overwritten.merged.extra_fields.unwrap()["CQZ"], "33");
    }

    #[test]
    fn identical_data_is_not_a_change() {
        let result = merge(&existing(), &existing(), ImportMode::Overwrite);
        assert!(result.changed.is_empty());
    }

    #[test]
    fn modes_use_lower_case_names_in_json() {
        assert_eq!(
            serde_json::to_string(&ImportMode::Merge).unwrap(),
            "\"merge\""
        );
        let mode: ImportMode = serde_json::from_str("\"overwrite\"").unwrap();
        assert_eq!(mode, ImportMode::Overwrite);
        assert_eq!(ImportMode::default(), ImportMode::Merge);
    }
}
