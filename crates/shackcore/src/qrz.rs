//! QRZ.com: settings, callsign lookups (the XML data service) and logbook upload (the
//! Logbook API). This module is the network-free part, shared and tested on its own: the
//! types the API exchanges, and reading what QRZ sends back. The Shack Server does the talking
//! (`crates/shack-server/src/qrz.rs`).
//!
//! QRZ's documentation: <https://www.qrz.com/docs/xml/current/> for lookups, and
//! <https://www.qrz.com/docs/logbook/QRZLogbookAPI.html> for the logbook.

use std::collections::BTreeMap;

use quick_xml::events::Event;
use quick_xml::reader::Reader;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::validate;

// ---------------------------------------------------------------------------------------------
// Settings

/// QRZ settings as the API shows them. Secrets are never sent back, only whether they are set.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct QrzSettings {
    /// The QRZ.com username (normally your callsign).
    pub username: String,
    /// Whether a QRZ.com password is stored (it is needed for lookups).
    pub has_password: bool,
    /// Whether a Logbook API key is stored (it is needed for upload).
    pub has_api_key: bool,
    /// Look callsigns up on QRZ when logging.
    pub lookups_enabled: bool,
    /// Upload QSOs to the QRZ logbook.
    pub sync_enabled: bool,
    /// Only QSOs on or after this date (`YYYY-MM-DD`) are uploaded. Set to the day upload is
    /// first switched on, so a whole history isn't sent by surprise; set it earlier to upload
    /// older QSOs too.
    pub upload_since: Option<String>,
}

/// QRZ settings as a client submits them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct QrzSettingsInput {
    pub username: String,
    /// A new password. Leave it out to keep the stored one; an empty string removes it.
    #[serde(default)]
    pub password: Option<String>,
    /// A new Logbook API key (from the logbook's Settings page on QRZ.com). Leave it out to
    /// keep the stored one; an empty string removes it.
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default = "yes")]
    pub lookups_enabled: bool,
    #[serde(default)]
    pub sync_enabled: bool,
    #[serde(default)]
    pub upload_since: Option<String>,
}

fn yes() -> bool {
    true
}

impl QrzSettingsInput {
    /// Checks and tidies the settings, returning every problem found.
    pub fn normalise(&mut self) -> Result<(), Vec<String>> {
        let mut problems = Vec::new();
        self.username = self.username.trim().to_owned();
        if self.username.len() > 64 || self.username.chars().any(char::is_whitespace) {
            problems.push("username: up to 64 characters, no spaces".to_owned());
        }
        if let Some(p) = &self.password
            && p.len() > 128
        {
            problems.push("password: up to 128 characters".to_owned());
        }
        if let Some(key) = &mut self.api_key {
            *key = key.trim().to_ascii_uppercase();
            if key.len() > 64 || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                problems.push(
                    "api_key: letters, digits and '-' only, as shown on QRZ (XXXX-XXXX-XXXX-XXXX)"
                        .to_owned(),
                );
            }
        }
        if let Some(date) = self.upload_since.take().filter(|d| !d.trim().is_empty()) {
            match validate::date(&date) {
                Ok(d) => self.upload_since = Some(d),
                Err(e) => problems.push(format!("upload_since: {e}")),
            }
        }
        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems)
        }
    }
}

/// The result of trying the stored settings against QRZ.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct QrzTestResult {
    /// Lookups: whether the username and password log in, and the subscription found.
    pub lookups: ServiceCheck,
    /// Upload: whether the API key opens a logbook, and which.
    pub logbook: ServiceCheck,
}

/// One part of [`QrzTestResult`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ServiceCheck {
    pub ok: bool,
    /// What was found, or what went wrong, in words.
    pub message: String,
}

// ---------------------------------------------------------------------------------------------
// Lookups

/// What a lookup service knows about a callsign. Fields the service doesn't give are absent.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct CallsignInfo {
    /// The callsign as the service has it (it may differ from what was asked, for instance
    /// without a `/P`).
    pub callsign: String,
    /// Full name: first name and surname.
    pub name: Option<String>,
    pub first_name: Option<String>,
    /// Town or city.
    pub qth: Option<String>,
    /// State, province or county.
    pub state: Option<String>,
    /// The DXCC country of the callsign.
    pub country: Option<String>,
    /// The country of the station's QSL mailing address, which for a DXpedition or a station
    /// with a QSL manager abroad is not the callsign's country.
    #[serde(default)]
    pub qsl_country: Option<String>,
    /// Maidenhead locator.
    pub grid: Option<String>,
    /// Latitude and longitude from the service (degrees north and east).
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    /// ADIF DXCC entity number.
    pub dxcc: Option<i64>,
    pub cq_zone: Option<i64>,
    pub itu_zone: Option<i64>,
    pub iota: Option<String>,
    pub email: Option<String>,
    /// QSL manager or routing ("via ...").
    pub qsl_via: Option<String>,
    /// Whether the station uses LoTW, eQSL, and paper QSL cards (by mail).
    pub lotw: Option<bool>,
    pub eqsl: Option<bool>,
    pub paper_qsl: Option<bool>,
    /// A picture the station has put on QRZ.
    pub image_url: Option<String>,
    /// Which service answered: `qrz`.
    pub source: String,
    /// When the service was asked, ISO 8601 UTC.
    pub fetched_at: String,
    /// True when the service couldn't be reached and this is an older saved answer.
    #[serde(default)]
    pub stale: bool,
}

/// What QRZ's XML service sent back.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct XmlReply {
    /// A session key, after a successful login (and repeated in later replies).
    pub session_key: Option<String>,
    /// An error, such as `Not found: K1ABC`, `Session Timeout` or a login failure.
    pub error: Option<String>,
    /// A notice, for instance about the subscription.
    pub message: Option<String>,
    /// When the subscription ends, or `non-subscriber`.
    pub subscription: Option<String>,
    /// The `<Callsign>` record, element names lower-cased.
    pub callsign: Option<BTreeMap<String, String>>,
}

impl XmlReply {
    /// True when the error means the session has expired or isn't valid, so logging in again
    /// should help.
    pub fn session_expired(&self) -> bool {
        self.error.as_deref().is_some_and(|e| {
            let e = e.to_ascii_lowercase();
            e.contains("session timeout") || e.contains("invalid session key")
        })
    }

    /// True when the error says the callsign isn't in QRZ's database.
    pub fn not_found(&self) -> bool {
        self.error
            .as_deref()
            .is_some_and(|e| e.to_ascii_lowercase().starts_with("not found"))
    }
}

/// Reads a reply from QRZ's XML service.
pub fn parse_xml(text: &str) -> Result<XmlReply, String> {
    let mut reader = Reader::from_str(text);
    let mut reply = XmlReply::default();
    let mut path: Vec<String> = Vec::new();
    let mut value = String::new();
    loop {
        match reader.read_event() {
            Err(e) => return Err(format!("QRZ sent XML that couldn't be read: {e}")),
            Ok(Event::Eof) => break,
            Ok(Event::Start(e)) => {
                path.push(e.local_name().as_ref().to_ascii_lowercase());
                value.clear();
            }
            Ok(Event::Text(t)) => value.push_str(&t.xml10_content()),
            Ok(Event::CData(t)) => value.push_str(&t.xml10_content()),
            Ok(Event::GeneralRef(r)) => {
                if let Ok(Some(c)) = r.resolve_char_ref() {
                    value.push(c);
                } else if let Some(s) = quick_xml::escape::resolve_predefined_entity(&r) {
                    value.push_str(s);
                }
            }
            Ok(Event::End(_)) => {
                let name = path.pop().unwrap_or_default();
                let parent = path.last().map(String::as_str);
                let text = value.trim().to_owned();
                value.clear();
                match (parent, name.as_str()) {
                    (Some("session"), "key") => reply.session_key = Some(text),
                    (Some("session"), "error") => reply.error = Some(text),
                    (Some("session"), "message") => reply.message = Some(text),
                    (Some("session"), "subexp") => reply.subscription = Some(text),
                    (Some("callsign"), field) if !text.is_empty() => {
                        reply
                            .callsign
                            .get_or_insert_with(BTreeMap::new)
                            .insert(field.to_owned(), text);
                    }
                    (_, "callsign") => {
                        reply.callsign.get_or_insert_with(BTreeMap::new);
                    }
                    _ => {}
                }
            }
            Ok(_) => {}
        }
    }
    Ok(reply)
}

/// Turns QRZ's `<Callsign>` record into [`CallsignInfo`].
pub fn callsign_info(record: &BTreeMap<String, String>, fetched_at: &str) -> CallsignInfo {
    let get = |k: &str| {
        record
            .get(k)
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
    };
    let number = |k: &str| get(k).and_then(|v| v.parse::<f64>().ok());
    let integer = |k: &str| get(k).and_then(|v| v.parse::<i64>().ok());
    let flag = |k: &str| get(k).map(|v| v == "1" || v.eq_ignore_ascii_case("Y"));
    let first_name = get("fname");
    // QRZ's `name` is the surname; `name_fmt` (when present) is the full name as the owner
    // wants it shown.
    let name = get("name_fmt").or_else(|| match (&first_name, get("name")) {
        (Some(f), Some(s)) => Some(format!("{f} {s}")),
        (Some(f), None) => Some(f.clone()),
        (None, s) => s,
    });
    let grid = get("grid").and_then(|g| validate::grid(&g).ok());
    CallsignInfo {
        callsign: get("call").unwrap_or_default().to_ascii_uppercase(),
        name,
        first_name,
        qth: get("addr2"),
        state: get("state"),
        // `land` is the DXCC country of the callsign; `country` is only where QSL cards are
        // posted, which for a DXpedition or a station with a manager is somewhere else
        // (5W1SA's cards go via Japan).
        country: get("land").or_else(|| get("country")),
        qsl_country: get("country"),
        grid,
        lat: number("lat"),
        lon: number("lon"),
        dxcc: integer("dxcc"),
        cq_zone: integer("cqzone"),
        itu_zone: integer("ituzone"),
        iota: get("iota"),
        email: get("email"),
        qsl_via: get("qslmgr"),
        lotw: flag("lotw"),
        eqsl: flag("eqsl"),
        paper_qsl: flag("mqsl"),
        image_url: get("image"),
        source: "qrz".to_owned(),
        fetched_at: fetched_at.to_owned(),
        stale: false,
    }
}

// ---------------------------------------------------------------------------------------------
// Logbook

/// Reads a reply from the QRZ Logbook API: `RESULT=OK&LOGID=123&COUNT=1`. Keys are upper-cased.
/// Values are taken as written (QRZ doesn't escape `REASON`).
pub fn parse_logbook_reply(body: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let body = body.trim();
    // REASON is free text and can itself contain '&', so everything after it belongs to it.
    let (head, reason) = match body.find("REASON=") {
        Some(i) => (&body[..i], Some(&body[i + "REASON=".len()..])),
        None => (body, None),
    };
    for pair in head.split('&').filter(|p| !p.is_empty()) {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        out.insert(k.trim().to_ascii_uppercase(), v.trim().to_owned());
    }
    if let Some(r) = reason {
        out.insert("REASON".into(), r.trim().to_owned());
    }
    out
}

/// QRZ's answer to a logbook `FETCH`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FetchReply {
    /// `OK`, or `FAIL` for a bad request (and sometimes for no matches).
    pub result: String,
    /// How many records matched, even if fewer were sent.
    pub count: u64,
    pub reason: Option<String>,
    /// The records, as ADIF text.
    pub adif: Option<String>,
}

/// Reads QRZ's answer to a logbook `FETCH`. The ADIF comes HTML-escaped (`&lt;call:5&gt;`), so
/// its `&`s don't separate fields: it runs from `ADIF=` to the next field QRZ adds, or the end.
pub fn parse_fetch_reply(body: &str) -> FetchReply {
    let (head, adif) = match body.find("ADIF=") {
        Some(start) => {
            let rest = &body[start + "ADIF=".len()..];
            let end = ["&RESULT=", "&COUNT=", "&LOGIDS=", "&REASON="]
                .iter()
                .filter_map(|m| rest.find(m))
                .min()
                .unwrap_or(rest.len());
            let head = format!("{}{}", &body[..start], &rest[end..]);
            (head, Some(unescape_adif(&rest[..end])))
        }
        None => (body.to_owned(), None),
    };
    let fields = parse_logbook_reply(&head);
    FetchReply {
        result: fields.get("RESULT").cloned().unwrap_or_default(),
        count: fields
            .get("COUNT")
            .and_then(|c| c.parse().ok())
            .unwrap_or(0),
        reason: fields.get("REASON").cloned().filter(|r| !r.is_empty()),
        adif: adif.filter(|a| !a.trim().is_empty()),
    }
}

/// Undoes the HTML escaping (and, should it be there, URL encoding) of fetched ADIF.
fn unescape_adif(text: &str) -> String {
    let text = if text.contains("%3C") || text.contains("%3c") {
        percent_decode(text)
    } else {
        text.to_owned()
    };
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                match std::str::from_utf8(&bytes[i + 1..i + 3])
                    .ok()
                    .and_then(|h| u8::from_str_radix(h, 16).ok())
                {
                    Some(b) => {
                        out.push(b);
                        i += 3;
                    }
                    None => {
                        out.push(b'%');
                        i += 1;
                    }
                }
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Background QRZ work that can be switched on or off.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct QrzAutomation {
    /// Look up stations heard or spotted that may be new for an award, or that are in the
    /// USA, so their state, zones and grid are known. At most one lookup a second.
    pub auto_lookup: bool,
    /// Download confirmations from the QRZ logbook every few hours.
    pub download_confirmations: bool,
}

/// One callsign whose country the fix changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct CountryChange {
    pub call: String,
    pub from: String,
    pub to: String,
    /// How many QSOs with it were changed.
    pub qsos: u64,
}

/// The fix for QSOs given the country of a station's QSL address instead of its callsign's.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct CountryFixStatus {
    pub running: bool,
    /// Callsigns to check, and how many have been.
    pub total: u64,
    pub done: u64,
    /// Callsigns, and QSOs, whose country was changed.
    pub changed_calls: u64,
    pub changed_qsos: u64,
    /// Callsigns QRZ doesn't know.
    pub not_found: u64,
    /// Callsigns that couldn't be looked up for another reason.
    pub failed: u64,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    /// Why it stopped early, or how it ended.
    pub message: Option<String>,
    /// The changes made, newest first (at most 500).
    pub changes: Vec<CountryChange>,
}

/// Downloading confirmations from the QRZ logbook.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ConfirmationsStatus {
    pub running: bool,
    /// When the last download finished, ISO 8601 UTC.
    pub last_run: Option<String>,
    /// The next download asks only for records changed since this date.
    pub since: Option<String>,
    /// What the last download found, in words.
    pub last_result: Option<String>,
    /// Whether the last download failed.
    pub last_failed: bool,
}

/// Automatic lookups of stations heard or spotted.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AutoLookupStatus {
    /// Callsigns waiting to be looked up.
    pub queued: u64,
    /// Lookups made since the server started.
    pub done: u64,
    /// The last callsign looked up.
    pub last: Option<String>,
}

/// Everything the QRZ background work is doing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct QrzJobsStatus {
    pub automation: QrzAutomation,
    pub country_fix: CountryFixStatus,
    pub confirmations: ConfirmationsStatus,
    pub auto_lookup: AutoLookupStatus,
}

/// What became of one QSO sent to the QRZ logbook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UploadOutcome {
    /// Added (or, when replacing, replaced).
    Accepted,
    /// QRZ already had it: counts as uploaded.
    AlreadyThere,
    /// Refused, with QRZ's reason.
    Refused(String),
}

/// Interprets QRZ's reply to an INSERT.
pub fn upload_outcome(reply: &BTreeMap<String, String>) -> UploadOutcome {
    let result = reply.get("RESULT").map(String::as_str).unwrap_or("");
    let reason = reply.get("REASON").cloned().unwrap_or_default();
    match result {
        "OK" | "REPLACE" => UploadOutcome::Accepted,
        _ if reason.to_ascii_lowercase().contains("duplicate") => UploadOutcome::AlreadyThere,
        _ if reason.is_empty() => UploadOutcome::Refused(format!(
            "QRZ answered {}",
            if result.is_empty() { "nothing" } else { result }
        )),
        _ => UploadOutcome::Refused(reason),
    }
}

/// The ADIF record sent to QRZ for a QSO: the normal export, less Shack Suite's own fields
/// and the QRZ upload status (which only means something to this log).
pub fn upload_record(qso: &crate::qso::Qso) -> String {
    crate::adif::write_record(qso)
        .lines()
        .filter(|line| {
            let upper = line.to_ascii_uppercase();
            !upper.starts_with("<APP_SHACKSUITE_") && !upper.starts_with("<QRZCOM_")
        })
        .filter(|line| !line.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// How upload to QRZ stands.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct QrzSyncStatus {
    pub enabled: bool,
    /// When upload last ran, ISO 8601 UTC.
    pub last_sync_at: Option<String>,
    /// What happened then, in words.
    pub last_sync_status: Option<String>,
    /// The error that stopped it, if one did.
    pub last_error: Option<String>,
    /// QSOs waiting to go (new, or changed since they went).
    pub pending: i64,
    /// QSOs QRZ refused. Each is tried again once it is changed, or with "Retry".
    pub failed: Vec<SyncFailure>,
}

/// A QSO QRZ refused.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct SyncFailure {
    pub qso_id: i64,
    pub callsign: String,
    pub qso_date: String,
    pub time_on: String,
    pub error: String,
    /// When it was refused, ISO 8601 UTC.
    pub at: String,
}

/// What one upload run did.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct QrzSyncReport {
    /// New QSOs QRZ accepted.
    pub uploaded: i64,
    /// QSOs changed since they were uploaded, replaced on QRZ.
    pub replaced: i64,
    /// QSOs QRZ already had.
    pub already_there: i64,
    /// QSOs QRZ refused this time.
    pub refused: i64,
    /// How things stand afterwards.
    pub status: QrzSyncStatus,
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOUND: &str = r#"<?xml version="1.0" encoding="utf-8" ?>
<QRZDatabase version="1.34" xmlns="http://xmldata.qrz.com">
  <Callsign>
    <call>AA7BQ</call>
    <fname>FRED L</fname>
    <name>LLOYD</name>
    <addr1>8711 E PINNACLE PEAK RD 193</addr1>
    <addr2>SCOTTSDALE</addr2>
    <state>AZ</state>
    <country>United States</country>
    <lat>34.23456</lat>
    <lon>-112.34356</lon>
    <grid>DM32af</grid>
    <dxcc>291</dxcc>
    <cqzone>3</cqzone>
    <ituzone>6</ituzone>
    <qslmgr>NONE &amp; DIRECT</qslmgr>
    <email>flloyd@qrz.com</email>
    <lotw>1</lotw>
    <eqsl>0</eqsl>
    <mqsl>1</mqsl>
    <image>https://example.com/aa7bq.jpg</image>
  </Callsign>
  <Session>
    <Key>2331uf894c4bd29f3923f3bacf02c532d7bd9</Key>
    <Count>123</Count>
    <SubExp>Wed Jan 1 12:34:03 2027</SubExp>
    <GMTime>Sun Aug 16 03:51:47 2026</GMTime>
  </Session>
</QRZDatabase>"#;

    #[test]
    fn fetch_replies_carry_escaped_adif() {
        let body = "RESULT=OK&COUNT=2&ADIF=&lt;call:5&gt;5W1SA &lt;app_qrzlog_status:1&gt;C \
                    &lt;comment:7&gt;A &amp; B&lt;eor&gt;\n&lt;call:4&gt;K1AB&lt;eor&gt;";
        let r = parse_fetch_reply(body);
        assert_eq!(r.result, "OK");
        assert_eq!(r.count, 2);
        let adif = r.adif.unwrap();
        assert!(adif.starts_with("<call:5>5W1SA <app_qrzlog_status:1>C <comment:7>A & B<eor>"));
        // ADIF first, fields after it.
        let r = parse_fetch_reply("ADIF=&lt;call:4&gt;K1AB&lt;eor&gt;&RESULT=OK&COUNT=1");
        assert_eq!((r.result.as_str(), r.count), ("OK", 1));
        assert_eq!(r.adif.as_deref(), Some("<call:4>K1AB<eor>"));
        // URL-encoded rather than escaped.
        let r = parse_fetch_reply("RESULT=OK&COUNT=1&ADIF=%3Ccall%3A4%3EK1AB%3Ceor%3E");
        assert_eq!(r.adif.as_deref(), Some("<call:4>K1AB<eor>"));
        let r = parse_fetch_reply("RESULT=FAIL&REASON=invalid option&COUNT=0");
        assert_eq!(r.result, "FAIL");
        assert_eq!(r.reason.as_deref(), Some("invalid option&COUNT=0"));
        assert!(r.adif.is_none());
    }

    #[test]
    fn a_lookup_reply_is_read() {
        let reply = parse_xml(FOUND).unwrap();
        assert_eq!(
            reply.session_key.as_deref(),
            Some("2331uf894c4bd29f3923f3bacf02c532d7bd9")
        );
        assert_eq!(
            reply.subscription.as_deref(),
            Some("Wed Jan 1 12:34:03 2027")
        );
        assert_eq!(reply.error, None);
        let info = callsign_info(reply.callsign.as_ref().unwrap(), "2026-12-04T00:00:00Z");
        assert_eq!(info.callsign, "AA7BQ");
        assert_eq!(info.name.as_deref(), Some("FRED L LLOYD"));
        assert_eq!(info.first_name.as_deref(), Some("FRED L"));
        assert_eq!(info.qth.as_deref(), Some("SCOTTSDALE"));
        assert_eq!(info.state.as_deref(), Some("AZ"));
        assert_eq!(info.grid.as_deref(), Some("DM32af"));
        assert_eq!((info.lat, info.lon), (Some(34.23456), Some(-112.34356)));
        assert_eq!(
            (info.dxcc, info.cq_zone, info.itu_zone),
            (Some(291), Some(3), Some(6))
        );
        assert_eq!(info.qsl_via.as_deref(), Some("NONE & DIRECT"));
        assert_eq!(
            (info.lotw, info.eqsl, info.paper_qsl),
            (Some(true), Some(false), Some(true))
        );
        assert_eq!(info.source, "qrz");
        assert!(!info.stale);
    }

    #[test]
    fn login_replies_and_errors_are_read() {
        let login = r#"<?xml version="1.0" ?><QRZDatabase version="1.34">
            <Session><Key>abc123</Key><Count>0</Count><SubExp>non-subscriber</SubExp>
            <Message>A subscription is required to access the complete record.</Message>
            </Session></QRZDatabase>"#;
        let r = parse_xml(login).unwrap();
        assert_eq!(r.session_key.as_deref(), Some("abc123"));
        assert_eq!(r.subscription.as_deref(), Some("non-subscriber"));
        assert!(r.message.unwrap().contains("subscription"));
        assert!(r.callsign.is_none());

        let missing = r#"<QRZDatabase><Session><Key>abc123</Key>
            <Error>Not found: ZZ9ZZZ</Error></Session></QRZDatabase>"#;
        let r = parse_xml(missing).unwrap();
        assert!(r.not_found());
        assert!(!r.session_expired());

        let expired =
            r#"<QRZDatabase><Session><Error>Session Timeout</Error></Session></QRZDatabase>"#;
        assert!(parse_xml(expired).unwrap().session_expired());
        let bad =
            r#"<QRZDatabase><Session><Error>Invalid session key</Error></Session></QRZDatabase>"#;
        assert!(parse_xml(bad).unwrap().session_expired());
        let wrong = r#"<QRZDatabase><Session><Error>Username/password incorrect</Error></Session></QRZDatabase>"#;
        let r = parse_xml(wrong).unwrap();
        assert!(!r.session_expired() && !r.not_found());

        assert!(parse_xml("<a></b>").is_err());
    }

    #[test]
    fn the_country_is_the_callsigns_not_the_mailing_address() {
        let mut record = BTreeMap::new();
        record.insert("call".to_owned(), "5W1SA".to_owned());
        record.insert("land".to_owned(), "Samoa".to_owned());
        record.insert("country".to_owned(), "Japan".to_owned());
        assert_eq!(
            callsign_info(&record, "t").country.as_deref(),
            Some("Samoa")
        );
        record.remove("land");
        assert_eq!(
            callsign_info(&record, "t").country.as_deref(),
            Some("Japan")
        );
    }

    #[test]
    fn a_bare_record_falls_back_sensibly() {
        let mut record = BTreeMap::new();
        record.insert("call".to_owned(), "zl2ab".to_owned());
        record.insert("name".to_owned(), "SMITH".to_owned());
        record.insert("land".to_owned(), "New Zealand".to_owned());
        record.insert("grid".to_owned(), "not a grid".to_owned());
        let info = callsign_info(&record, "t");
        assert_eq!(info.callsign, "ZL2AB");
        assert_eq!(info.name.as_deref(), Some("SMITH"));
        assert_eq!(info.country.as_deref(), Some("New Zealand"));
        assert_eq!(info.grid, None);
        assert_eq!(info.lotw, None);
    }

    #[test]
    fn logbook_replies_are_read() {
        let ok = parse_logbook_reply("RESULT=OK&LOGID=130877825&COUNT=1");
        assert_eq!(ok["RESULT"], "OK");
        assert_eq!(ok["LOGID"], "130877825");
        assert_eq!(upload_outcome(&ok), UploadOutcome::Accepted);
        let replaced = parse_logbook_reply("RESULT=REPLACE&LOGID=1&COUNT=1");
        assert_eq!(upload_outcome(&replaced), UploadOutcome::Accepted);
        let dupe = parse_logbook_reply(
            "RESULT=FAIL&REASON=Unable to add QSO to database: duplicate&EXTENDED=",
        );
        assert_eq!(upload_outcome(&dupe), UploadOutcome::AlreadyThere);
        let refused = parse_logbook_reply(
            "RESULT=FAIL&REASON=wrong station_callsign for this logbook ZL2CH & friends",
        );
        assert_eq!(
            upload_outcome(&refused),
            UploadOutcome::Refused(
                "wrong station_callsign for this logbook ZL2CH & friends".into()
            )
        );
        let auth = parse_logbook_reply("RESULT=AUTH");
        assert_eq!(
            upload_outcome(&auth),
            UploadOutcome::Refused("QRZ answered AUTH".into())
        );
        let status = parse_logbook_reply("RESULT=OK&COUNT=1234&CALLSIGN=ZL2CH&BOOKID=99");
        assert_eq!(status["CALLSIGN"], "ZL2CH");
    }

    #[test]
    fn settings_are_checked() {
        let mut s = QrzSettingsInput {
            username: " zl2ch ".into(),
            api_key: Some(" abcd-1234-ef56-7890 ".into()),
            upload_since: Some("2026-12-04".into()),
            ..Default::default()
        };
        s.normalise().unwrap();
        assert_eq!(s.username, "zl2ch");
        assert_eq!(s.api_key.as_deref(), Some("ABCD-1234-EF56-7890"));
        let mut bad = QrzSettingsInput {
            username: "two words".into(),
            api_key: Some("not a key!".into()),
            upload_since: Some("2026-13-40".into()),
            ..Default::default()
        };
        assert_eq!(bad.normalise().unwrap_err().len(), 3);
        // An empty date means none.
        let mut blank = QrzSettingsInput {
            upload_since: Some(" ".into()),
            ..Default::default()
        };
        blank.normalise().unwrap();
        assert_eq!(blank.upload_since, None);
        // Lookups default to on when a client doesn't say.
        let parsed: QrzSettingsInput = serde_json::from_str(r#"{"username":"x"}"#).unwrap();
        assert!(parsed.lookups_enabled && !parsed.sync_enabled);
    }
}
