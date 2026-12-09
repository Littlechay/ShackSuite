//! eQSL.cc: settings, reading the replies of its upload and inbox-download programs, and the
//! inbox's records.
//!
//! - **Upload** posts an ADIF file to `ImportADIF.cfm`. eQSL answers with an HTML page whose
//!   lines say what happened: `Result: x out of y records added`, `Warning: ... Duplicate` for
//!   a QSO already there, other `Warning:` lines for records it refused, and `Error:` lines when
//!   nothing was done (a wrong password, say).
//! - **Download** asks `DownloadInBox.cfm` for the inbox: the eQSLs other stations have sent.
//!   eQSL builds an ADIF file and answers with a page linking to it ("Your ADIF log file has
//!   been built"); the file is then fetched. Each record is a card received, and is matched to
//!   a QSO in the log as LoTW confirmations are.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::adif::AdifRecord;
use crate::lotw::{LotwQsl, QslDownloadReport};
use crate::qrz::SyncFailure;

/// eQSL settings as clients see them. The password is never sent back.
#[derive(Debug, Clone, Default, PartialEq, Serialize, ToSchema)]
pub struct EqslSettings {
    /// eQSL username: the callsign the account is for.
    pub username: String,
    pub has_password: bool,
    /// The QTH nickname, for accounts with more than one location for the callsign. Empty
    /// for the usual single one.
    pub qth_nickname: String,
    /// Only QSOs made as this callsign (or with no station callsign recorded) are uploaded.
    /// Empty means the eQSL username.
    pub upload_callsign: String,
    /// Only QSOs on or after this date are uploaded.
    pub upload_since: Option<String>,
    pub auto_upload: bool,
    pub auto_download: bool,
}

/// Changes to the eQSL settings. A password left out is kept; an empty one is removed.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, ToSchema)]
#[serde(default)]
pub struct EqslSettingsInput {
    pub username: String,
    pub password: Option<String>,
    pub qth_nickname: String,
    pub upload_callsign: String,
    pub upload_since: Option<String>,
    pub auto_upload: bool,
    pub auto_download: bool,
}

impl EqslSettingsInput {
    /// Trims the text fields and checks the callsigns and date.
    pub fn validated(mut self) -> Result<Self, String> {
        self.username = self.username.trim().to_ascii_uppercase();
        if !self.username.is_empty() {
            crate::validate::callsign(&self.username)
                .map_err(|_| format!("'{}' isn't a callsign", self.username))?;
        }
        self.qth_nickname = self.qth_nickname.trim().to_owned();
        self.upload_callsign = self.upload_callsign.trim().to_ascii_uppercase();
        if !self.upload_callsign.is_empty() {
            crate::validate::callsign(&self.upload_callsign)?;
        }
        self.upload_since = match self.upload_since.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(d) => Some(crate::validate::date(d)?),
        };
        if (self.auto_download || self.auto_upload) && self.username.is_empty() {
            return Err("enter your eQSL username first".into());
        }
        Ok(self)
    }
}

/// What an upload did.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct EqslUploadReport {
    /// QSOs sent.
    pub qsos: u64,
    /// QSOs eQSL added.
    pub added: u64,
    /// QSOs eQSL already had.
    pub duplicates: u64,
    /// QSOs eQSL refused; they aren't tried again until they change.
    pub rejected: u64,
    /// QSOs marked as uploaded (added or already there).
    pub marked_sent: u64,
    /// What happened, in words.
    pub message: String,
    /// eQSL's warnings and cautions, for checking (at most 50).
    pub warnings: Vec<String>,
    pub at: String,
}

/// How eQSL sync stands.
#[derive(Debug, Clone, Default, PartialEq, Serialize, ToSchema)]
pub struct EqslStatus {
    pub settings: EqslSettings,
    /// QSOs waiting to be uploaded (from the upload start date, as the upload callsign).
    pub pending_upload: i64,
    /// QSOs uploaded to eQSL and with no eQSL back yet.
    pub awaiting_confirmation: i64,
    /// QSOs with an eQSL received.
    pub confirmed: i64,
    /// The next download asks for eQSLs that reached eQSL after this (`YYYY-MM-DD HH:MM` UTC).
    pub received_since: Option<String>,
    pub last_download: Option<QslDownloadReport>,
    pub last_upload: Option<EqslUploadReport>,
    /// QSOs eQSL refused, newest first.
    pub failed: Vec<SyncFailure>,
    /// The last problem, if the last run failed.
    pub last_error: Option<String>,
    /// A download or upload is running now.
    pub busy: bool,
}

/// The result of checking the eQSL login.
#[derive(Debug, Clone, Default, PartialEq, Serialize, ToSchema)]
pub struct EqslTestResult {
    pub login_ok: bool,
    pub login_message: String,
}

/// The text of an HTML page as lines, tags removed.
fn page_lines(html: &str) -> Vec<String> {
    let mut text = String::new();
    let mut inside = false;
    let mut tag = String::new();
    for c in html.chars() {
        match c {
            '<' => {
                inside = true;
                tag.clear();
            }
            '>' if inside => {
                inside = false;
                let t = tag.to_ascii_lowercase();
                if t.starts_with("br")
                    || t.starts_with("/p")
                    || t.starts_with("p")
                    || t.starts_with("/li")
                    || t.starts_with("/div")
                    || t.starts_with("/tr")
                    || t.starts_with("/h")
                {
                    text.push('\n');
                } else {
                    text.push(' ');
                }
            }
            _ if inside => tag.push(c),
            _ => text.push(c),
        }
    }
    text.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .collect()
}

/// What eQSL said about an upload.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UploadReply {
    /// From `Result: x out of y records added`.
    pub added: Option<u64>,
    pub total: Option<u64>,
    /// `Warning: ... Duplicate` lines.
    pub duplicates: u64,
    /// Other `Warning:` lines: records eQSL refused.
    pub refused: Vec<String>,
    /// `Caution:` lines: imported, but worth a look.
    pub cautions: Vec<String>,
    /// The first `Error:` line: nothing (more) was imported.
    pub error: Option<String>,
}

impl UploadReply {
    /// Whether every record sent is on eQSL now (added, or there already).
    pub fn all_in(&self) -> bool {
        self.error.is_none()
            && self.refused.is_empty()
            && matches!((self.added, self.total), (Some(a), Some(t)) if a + self.duplicates >= t)
    }
}

/// Reads the page `ImportADIF.cfm` answers with.
pub fn read_upload_reply(html: &str) -> UploadReply {
    let mut reply = UploadReply::default();
    for line in page_lines(html) {
        let lower = line.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("result:") {
            // "x out of y records added"
            let numbers: Vec<u64> = rest
                .split_whitespace()
                .filter_map(|w| w.parse().ok())
                .collect();
            if numbers.len() >= 2 {
                reply.added = Some(numbers[0]);
                reply.total = Some(numbers[1]);
            }
        } else if lower.starts_with("warning:") {
            if lower.contains("duplicate") {
                reply.duplicates += 1;
            } else {
                reply.refused.push(line);
            }
        } else if lower.starts_with("caution:") {
            reply.cautions.push(line);
        } else if lower.starts_with("error:") && reply.error.is_none() {
            reply.error = Some(line);
        }
    }
    reply
}

/// What an inbox download page said: where the ADIF file is, that there was nothing to
/// send, or why eQSL refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InboxReply {
    /// The link to the ADIF file, as written on the page (often relative).
    File(String),
    /// eQSL has nothing for the request.
    Empty,
    Refused(String),
}

/// Reads the page `DownloadInBox.cfm` answers with.
pub fn read_inbox_reply(html: &str) -> InboxReply {
    let lower = html.to_ascii_lowercase();
    if lower.contains("your adif log file has been built") {
        // The first link to a .adi file.
        let mut from = 0;
        while let Some(i) = lower[from..].find("href=") {
            let start = from + i + 5;
            let quote = html[start..].chars().next();
            let (body, end_char) = match quote {
                Some(q @ ('"' | '\'')) => (&html[start + 1..], q),
                _ => (&html[start..], ' '),
            };
            let end = body
                .find(|c: char| c == end_char || c == '>' || (end_char == ' ' && c.is_whitespace()))
                .unwrap_or(body.len());
            let link = body[..end].trim();
            if link.to_ascii_lowercase().ends_with(".adi") {
                return InboxReply::File(link.to_owned());
            }
            from = start;
        }
        return InboxReply::Refused("eQSL built the file but the page had no link to it".into());
    }
    let lines = page_lines(html);
    if let Some(e) = lines
        .iter()
        .find(|l| l.to_ascii_lowercase().starts_with("error"))
    {
        let e_lower = e.to_ascii_lowercase();
        if e_lower.contains("no such username") || e_lower.contains("password") {
            return InboxReply::Refused(
                "eQSL refused the username or password (check the QTH nickname too)".into(),
            );
        }
        if e_lower.contains("no log entries") || e_lower.contains("no records") {
            return InboxReply::Empty;
        }
        return InboxReply::Refused(format!("eQSL: {e}"));
    }
    if lower.contains("no log entries") || lower.contains("you have no") {
        return InboxReply::Empty;
    }
    let snippet: String = lines.join(" ").chars().take(160).collect();
    InboxReply::Refused(format!("eQSL didn't build a file: {snippet}"))
}

fn get<'a>(record: &'a AdifRecord, name: &str) -> Option<&'a str> {
    record
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.trim())
        .filter(|v| !v.is_empty())
}

/// Reads one inbox record: an eQSL received. `None` if it lacks what's needed to match it.
pub fn inbox_qsl(record: &AdifRecord) -> Option<LotwQsl> {
    let mut qsl = LotwQsl::from_record(record)?;
    // Every inbox record is a card received.
    qsl.confirmed = true;
    let date = get(record, "EQSL_QSLRDATE")
        .or_else(|| get(record, "QSLRDATE"))
        .or_else(|| get(record, "QSLSDATE"));
    qsl.qsl_date = date.and_then(|d| {
        let d: String = d.chars().filter(char::is_ascii_digit).collect();
        (d.len() >= 8)
            .then(|| format!("{}-{}-{}", &d[0..4], &d[4..6], &d[6..8]))
            .and_then(|d| crate::validate::date(&d).ok())
    });
    // The inbox is the other station's view: its STATION_CALLSIGN is theirs, not ours.
    qsl.station_callsign = None;
    // Zones and IOTA aren't in the inbox; what LotwQsl read from such fields isn't eQSL's to
    // vouch for, so only the grid (the sender's own) is kept.
    qsl.state = None;
    qsl.county = None;
    qsl.iota = None;
    qsl.dxcc = None;
    qsl.cq_zone = None;
    qsl.itu_zone = None;
    qsl.credit_granted = None;
    Some(qsl)
}

/// The `RcvdSince` value eQSL wants: `YYYYMMDDHHMM`, from `YYYY-MM-DD HH:MM`.
pub fn rcvd_since(stamp: &str) -> String {
    stamp
        .chars()
        .filter(char::is_ascii_digit)
        .take(12)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adif;

    #[test]
    fn an_upload_reply_is_read() {
        let page = "<html><!-- Reply form eQSL.cc ADIF Real-time Interface --><body>\
            Information: Received 512 bytes<BR>\
            Warning: Y=2026 M=12 D=07 Bad record: Duplicate<BR>\
            Warning: Y=2026 M=12 D=07 Bad Callsign: K3RH/\\<BR>\
            Caution: ProgramID or Logger not found<BR>\
            Result: 1 out of 3 records added<BR></body></html>";
        let r = read_upload_reply(page);
        assert_eq!((r.added, r.total, r.duplicates), (Some(1), Some(3), 1));
        assert_eq!(r.refused.len(), 1);
        assert!(r.refused[0].contains("Bad Callsign"));
        assert_eq!(r.cautions.len(), 1);
        assert!(!r.all_in());

        let ok = read_upload_reply(
            "Result: 2 out of 3 records added<br>Warning: Y=2026 M=12 D=07 Bad record: Duplicate",
        );
        assert!(ok.all_in());
        let refused = read_upload_reply("<p>Error: No match on eQSL_User/eQSL_Pswd</p>");
        assert!(refused.error.unwrap().contains("No match"));
    }

    #[test]
    fn an_inbox_reply_is_read() {
        let built = "<HTML><BODY><CENTER><H3>Your ADIF log file has been built</H3>\
            <LI><A HREF=\"../downloadedfiles/ZL1OSC1234.adi\">.ADI file</A>\
            <LI><A HREF=\"../downloadedfiles/ZL1OSC1234.txt\">.TXT file</A></BODY></HTML>";
        assert_eq!(
            read_inbox_reply(built),
            InboxReply::File("../downloadedfiles/ZL1OSC1234.adi".into())
        );
        assert!(matches!(
            read_inbox_reply("<body>Error: No such Username/Password found</body>"),
            InboxReply::Refused(m) if m.contains("password")
        ));
        assert_eq!(
            read_inbox_reply("<body>Error: You have no log entries</body>"),
            InboxReply::Empty
        );
    }

    #[test]
    fn an_inbox_record_is_a_card_received() {
        let text = "<PROGRAMID:4>eQSL<EOH>\n<CALL:5>JA1QA<QSO_DATE:8>20261201<TIME_ON:4>0930\
            <BAND:3>20M<MODE:3>FT8<QSL_SENT:1>Y<QSL_SENT_VIA:1>E<GRIDSQUARE:4>PM95\
            <STATION_CALLSIGN:5>JA1QA<QSLSDATE:8>20261202<EOR>\n";
        let parsed = adif::parse(text.as_bytes()).unwrap();
        let q = inbox_qsl(&parsed.records[0]).unwrap();
        assert_eq!(q.call, "JA1QA");
        assert!(q.confirmed);
        assert_eq!(q.time, "09:30:00");
        assert_eq!(q.qsl_date.as_deref(), Some("2026-12-02"));
        assert_eq!(q.grid.as_deref(), Some("PM95"));
        assert_eq!(q.station_callsign, None);
    }

    #[test]
    fn settings_are_checked() {
        let input = EqslSettingsInput {
            auto_download: true,
            ..Default::default()
        };
        assert!(input.clone().validated().is_err(), "needs a username");
        let ok = EqslSettingsInput {
            username: " zl1osc ".into(),
            ..input
        }
        .validated()
        .unwrap();
        assert_eq!(ok.username, "ZL1OSC");
        assert_eq!(rcvd_since("2026-12-08 21:05"), "202612082105");
    }
}
