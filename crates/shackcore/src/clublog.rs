//! Club Log: settings, the QSOs sent to it, and reading its replies.
//!
//! Club Log's REST API (`https://clublog.org/api/v1`) takes a token each user creates under
//! Settings, API on Club Log (it starts `cl_`), sent as `Authorization: Bearer`. Every
//! request names the program and the token owner's callsign in its User-Agent.
//!
//! - **Upload:** `POST /qso/batch` with up to 100 QSOs. Each comes back `created`, `updated`,
//!   `duplicate` or `rejected` (with a reason), with Club Log's `qsoid` for it. A test-mode
//!   token checks everything and stores nothing (the qsoid is empty).
//! - **Matches:** `GET /logs/{call}/matches?since=` pages through the QSOs Club Log has also
//!   found in the other station's log, following `next_cursor`.
//!
//! Club Log's public pages describe the replies but don't show every field, so the readers
//! here look for the fields under the names Club Log uses elsewhere and keep going when a
//! field is missing; what couldn't be read is reported, not guessed.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;

use crate::lotw::{LotwQsl, QslDownloadReport};
use crate::qrz::SyncFailure;
use crate::spot::ModeGroup;

/// Club Log settings as clients see them. The token is never sent back.
#[derive(Debug, Clone, Default, PartialEq, Serialize, ToSchema)]
pub struct ClublogSettings {
    /// The callsign whose Club Log log this is (it must be on the token's account).
    pub callsign: String,
    pub has_token: bool,
    /// Only QSOs on or after this date are uploaded.
    pub upload_since: Option<String>,
    pub auto_upload: bool,
    pub auto_download: bool,
}

/// Changes to the Club Log settings. A token left out is kept; an empty one is removed.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, ToSchema)]
#[serde(default)]
pub struct ClublogSettingsInput {
    pub callsign: String,
    pub token: Option<String>,
    pub upload_since: Option<String>,
    pub auto_upload: bool,
    pub auto_download: bool,
}

impl ClublogSettingsInput {
    pub fn validated(mut self) -> Result<Self, String> {
        self.callsign = self.callsign.trim().to_ascii_uppercase();
        if !self.callsign.is_empty() {
            crate::validate::callsign(&self.callsign)
                .map_err(|_| format!("'{}' isn't a callsign", self.callsign))?;
        }
        if let Some(t) = &mut self.token {
            *t = t.trim().to_owned();
        }
        self.upload_since = match self.upload_since.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(d) => Some(crate::validate::date(d)?),
        };
        if (self.auto_download || self.auto_upload) && self.callsign.is_empty() {
            return Err("enter the callsign of your Club Log log first".into());
        }
        Ok(self)
    }
}

/// What an upload did.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ClublogUploadReport {
    /// QSOs sent.
    pub qsos: u64,
    pub created: u64,
    pub updated: u64,
    /// QSOs Club Log already had.
    pub duplicates: u64,
    /// QSOs Club Log refused; they aren't tried again until they change.
    pub rejected: u64,
    /// QSOs marked as uploaded.
    pub marked_sent: u64,
    /// The token is a test-mode one: Club Log checked the QSOs and stored nothing, so none
    /// were marked uploaded.
    pub test_mode: bool,
    pub message: String,
    /// Club Log's warnings, for checking (at most 50).
    pub warnings: Vec<String>,
    pub at: String,
}

/// How Club Log sync stands.
#[derive(Debug, Clone, Default, PartialEq, Serialize, ToSchema)]
pub struct ClublogStatus {
    pub settings: ClublogSettings,
    /// QSOs waiting to be uploaded (from the start date, made as the Club Log callsign).
    pub pending_upload: i64,
    /// QSOs uploaded to Club Log.
    pub uploaded: i64,
    /// QSOs Club Log has matched in the other station's log.
    pub matched: i64,
    /// The next download asks for matches Club Log found after this.
    pub matches_since: Option<String>,
    pub last_download: Option<QslDownloadReport>,
    pub last_upload: Option<ClublogUploadReport>,
    /// QSOs Club Log refused, newest first.
    pub failed: Vec<SyncFailure>,
    pub last_error: Option<String>,
    /// The start of Club Log's last answer that couldn't be read, to help work out why.
    pub last_reply: Option<String>,
    pub busy: bool,
}

/// The result of checking the token.
#[derive(Debug, Clone, Default, PartialEq, Serialize, ToSchema)]
pub struct ClublogTestResult {
    pub ok: bool,
    pub message: String,
}

/// Club Log's answer for one QSO sent.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemResult {
    /// `created`, `updated`, `duplicate` or `rejected` (lower case); empty if not given.
    pub status: String,
    pub qsoid: Option<i64>,
    /// The reason or warning, if any.
    pub message: Option<String>,
    pub test_mode: bool,
}

impl ItemResult {
    /// Whether Club Log has the QSO now.
    pub fn stored(&self) -> bool {
        matches!(self.status.as_str(), "created" | "updated" | "duplicate")
    }
}

fn text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_owned()),
        Value::Number(n) => Some(n.to_string()),
        Value::Object(o) => o.get("message").and_then(text),
        _ => None,
    }
}

fn field<'a>(v: &'a Value, names: &[&str]) -> Option<&'a Value> {
    names
        .iter()
        .find_map(|n| v.get(*n).filter(|x| !x.is_null()))
}

fn number(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// Reads one QSO's result.
pub fn item_result(v: &Value) -> ItemResult {
    ItemResult {
        status: field(v, &["status", "result"])
            .and_then(text)
            .unwrap_or_default()
            .to_ascii_lowercase(),
        qsoid: field(v, &["qsoid", "qso_id"]).and_then(number),
        message: field(v, &["message", "reason", "error", "warning", "details"]).and_then(text),
        test_mode: field(v, &["test_mode"]).is_some_and(|t| t.as_bool() == Some(true)),
    }
}

/// The list in a reply: the reply itself if it is one, else the first of the usual names.
fn list<'a>(v: &'a Value, names: &[&str]) -> Option<&'a Vec<Value>> {
    if let Value::Array(a) = v {
        return Some(a);
    }
    if let Some(a) = names
        .iter()
        .find_map(|n| v.get(*n).and_then(Value::as_array))
    {
        return Some(a);
    }
    // Else the only list there is.
    let mut lists = v.as_object()?.values().filter_map(Value::as_array);
    let first = lists.next()?;
    lists.next().is_none().then_some(first)
}

/// Reads the answer to a batch upload of `sent` QSOs: one result each, in order.
pub fn batch_results(reply: &Value, sent: usize) -> Result<Vec<ItemResult>, String> {
    let items = list(reply, &["results", "qsos", "items", "data"])
        .ok_or("Club Log's answer had no list of results")?;
    if items.len() != sent {
        return Err(format!(
            "Club Log answered for {} QSOs, not the {sent} sent",
            items.len()
        ));
    }
    let test_mode = reply.get("test_mode").and_then(Value::as_bool) == Some(true);
    Ok(items
        .iter()
        .map(|i| {
            let mut r = item_result(i);
            r.test_mode |= test_mode;
            r
        })
        .collect())
}

/// The message in an error reply: `{"error":{"code","message","details"}}`, or a bare
/// `message`.
pub fn error_message(reply: &Value) -> Option<String> {
    field(reply, &["error", "message"]).and_then(text)
}

/// A band as Club Log gives it (`20`, `"20m"`, `70` for 70 cm) in ADIF's lower-case form.
pub fn band(v: &Value) -> Option<String> {
    let raw = text(v)?.to_ascii_lowercase();
    if raw.ends_with('m') {
        return Some(raw);
    }
    Some(match raw.as_str() {
        "70" | "33" | "23" | "13" | "9" | "3" => format!("{raw}cm"),
        _ => format!("{raw}m"),
    })
}

/// One page of matches.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MatchPage {
    /// Each match as a QSL record (`None` for one that couldn't be read).
    pub matches: Vec<Option<LotwQsl>>,
    /// Club Log's id for each match's QSO in the user's log, where given (same order).
    pub qsoids: Vec<Option<i64>>,
    pub next_cursor: Option<String>,
}

/// Reads a page of `GET /logs/{call}/matches`.
pub fn match_page(reply: &Value) -> Result<MatchPage, String> {
    let rows = list(reply, &["matches", "data", "items"])
        .ok_or("Club Log's answer had no list of matches")?;
    let cursor = field(reply, &["next_cursor"])
        .or_else(|| reply.get("meta").and_then(|m| field(m, &["next_cursor"])))
        .or_else(|| {
            reply
                .get("pagination")
                .and_then(|m| field(m, &["next_cursor"]))
        })
        .and_then(text);
    Ok(MatchPage {
        qsoids: rows
            .iter()
            .map(|r| field(r, &["qsoid", "qso_id"]).and_then(number))
            .collect(),
        matches: rows.iter().map(match_row).collect(),
        next_cursor: cursor,
    })
}

fn match_row(r: &Value) -> Option<LotwQsl> {
    let call = field(r, &["dxcall", "callsign", "worked", "other_call", "call"])
        .and_then(text)?
        .to_ascii_uppercase();
    let (date, time) = match field(
        r,
        &["qsodate", "datetime", "qso_datetime", "date_time", "time"],
    )
    .and_then(text)
    {
        Some(dt) => split_datetime(&dt)?,
        None => {
            let d = field(r, &["qso_date", "date"]).and_then(text)?;
            let t = field(r, &["time_on"]).and_then(text).unwrap_or_default();
            split_datetime(&format!("{d} {t}"))?
        }
    };
    let mode = field(r, &["mode"])
        .and_then(text)
        .unwrap_or_default()
        .to_ascii_uppercase();
    Some(LotwQsl {
        call,
        band: field(r, &["band"]).and_then(band),
        group: (!mode.is_empty()).then(|| ModeGroup::of(&mode)),
        mode,
        date,
        time,
        confirmed: true,
        qsl_date: field(
            r,
            &["matched_at", "match_date", "matched", "found_at", "found"],
        )
        .and_then(text)
        .and_then(|t| split_datetime(&t).map(|(d, _)| d)),
        dxcc: field(r, &["dxcc", "dxcc_num", "entity", "adif"]).and_then(number),
        ..LotwQsl::default()
    })
}

/// `2026-01-02T14:03:00Z`, `2026-01-02 14:03`, `20260102 1403`... to `YYYY-MM-DD` and
/// `HH:MM:SS`.
pub fn split_datetime(raw: &str) -> Option<(String, String)> {
    let digits: String = raw.chars().filter(char::is_ascii_digit).collect();
    if digits.len() < 8 {
        return None;
    }
    let date = crate::validate::date(&format!(
        "{}-{}-{}",
        &digits[0..4],
        &digits[4..6],
        &digits[6..8]
    ))
    .ok()?;
    let t = &digits[8..];
    let time = match t.len() {
        0 => "00:00:00".to_owned(),
        n if n >= 6 => format!("{}:{}:{}", &t[0..2], &t[2..4], &t[4..6]),
        n if n >= 4 => format!("{}:{}:00", &t[0..2], &t[2..4]),
        _ => return None,
    };
    let time = crate::validate::time(&time).ok()?;
    Some((date, time))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn batch_results_are_read_in_order() {
        let reply = json!({"results": [
            {"status": "created", "qsoid": 123},
            {"status": "duplicate", "qsoid": "124"},
            {"status": "rejected", "message": "Invalid band"}
        ]});
        let r = batch_results(&reply, 3).unwrap();
        assert!(r[0].stored() && r[1].stored() && !r[2].stored());
        assert_eq!(r[1].qsoid, Some(124));
        assert_eq!(r[2].message.as_deref(), Some("Invalid band"));
        assert!(
            batch_results(&reply, 2).is_err(),
            "a count that doesn't add up"
        );
        // A bare list, and test mode.
        let r = batch_results(
            &json!({"test_mode": true, "qsos": [{"result": "created", "qsoid": null}]}),
            1,
        )
        .unwrap();
        assert!(r[0].test_mode && r[0].qsoid.is_none());
    }

    #[test]
    fn errors_are_read() {
        let e = json!({"error": {"code": "unauthorised", "message": "Token not recognised", "details": null}});
        assert_eq!(error_message(&e).as_deref(), Some("Token not recognised"));
        assert_eq!(
            error_message(&json!({"message": "Bad band"})).as_deref(),
            Some("Bad band")
        );
    }

    #[test]
    fn bands_come_in_metres() {
        assert_eq!(band(&json!(20)).as_deref(), Some("20m"));
        assert_eq!(band(&json!("40")).as_deref(), Some("40m"));
        assert_eq!(band(&json!("70")).as_deref(), Some("70cm"));
        assert_eq!(band(&json!("2m")).as_deref(), Some("2m"));
    }

    #[test]
    fn a_page_of_matches_is_read() {
        let reply = json!({
            "matches": [
                {"dxcall": "VK0IR", "dxcc": 111, "datetime": "2026-01-02T14:03:00Z", "band": 20, "mode": "CW", "qsoid": 77},
                {"callsign": "K3RH", "qso_date": "2026-12-07", "time_on": "07:47", "band": "40", "mode": "FT8"},
                {"dxcall": "YB9UA", "dxcc": 327, "qsodate": "2025-04-13T09:16:00Z", "band": "30", "mode": "FT8"},
                {"nonsense": true}
            ],
            "next_cursor": "abc"
        });
        let p = match_page(&reply).unwrap();
        assert_eq!(p.next_cursor.as_deref(), Some("abc"));
        let a = p.matches[0].as_ref().unwrap();
        assert_eq!(
            (a.call.as_str(), a.date.as_str(), a.time.as_str()),
            ("VK0IR", "2026-01-02", "14:03:00")
        );
        assert_eq!(a.band.as_deref(), Some("20m"));
        assert_eq!(a.dxcc, Some(111));
        assert_eq!(p.qsoids[0], Some(77));
        let b = p.matches[1].as_ref().unwrap();
        assert_eq!((b.call.as_str(), b.time.as_str()), ("K3RH", "07:47:00"));
        assert_eq!(b.mode_group(), ModeGroup::Digital);
        // As Club Log really sends them.
        let c = p.matches[2].as_ref().unwrap();
        assert_eq!(
            (c.call.as_str(), c.date.as_str(), c.time.as_str()),
            ("YB9UA", "2025-04-13", "09:16:00")
        );
        assert_eq!(c.band.as_deref(), Some("30m"));
        assert!(p.matches[3].is_none());
        assert_eq!(
            match_page(&json!({"matches": []})).unwrap().next_cursor,
            None
        );
    }
}
