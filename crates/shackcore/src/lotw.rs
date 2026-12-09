//! ARRL Logbook of the World: settings, reading LoTW's confirmation reports, and what TQSL's
//! exit codes mean.
//!
//! Downloading confirmations needs only the LoTW username and password: LoTW's
//! `lotwreport.adi` returns QSL records as ADIF. Uploading needs TQSL, ARRL's signing
//! program, with the operator's callsign certificate and a Station Location set up in it;
//! the server runs TQSL in batch mode to sign and upload a file of QSOs.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::adif::AdifRecord;
use crate::spot::ModeGroup;

/// LoTW settings as clients see them. The password is never sent back.
#[derive(Debug, Clone, Default, PartialEq, Serialize, ToSchema)]
pub struct LotwSettings {
    /// LoTW website username (usually the callsign).
    pub username: String,
    pub has_password: bool,
    /// Whether a password for the callsign certificate is stored.
    pub has_certificate_password: bool,
    /// Full path of TQSL; empty means the server looks in the usual places.
    pub tqsl_path: String,
    /// The TQSL Station Location that signs uploads.
    pub station_location: String,
    /// Only QSOs made as this callsign (or with no station callsign recorded) are uploaded.
    /// Empty means the station callsign in the station settings.
    pub upload_callsign: String,
    /// Only QSOs on or after this date are uploaded.
    pub upload_since: Option<String>,
    pub auto_upload: bool,
    pub auto_download: bool,
}

/// Changes to the LoTW settings. A password left out is kept; an empty one is removed.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, ToSchema)]
#[serde(default)]
pub struct LotwSettingsInput {
    pub username: String,
    pub password: Option<String>,
    pub certificate_password: Option<String>,
    pub tqsl_path: String,
    pub station_location: String,
    pub upload_callsign: String,
    pub upload_since: Option<String>,
    pub auto_upload: bool,
    pub auto_download: bool,
}

impl LotwSettingsInput {
    /// Trims the text fields and checks the date.
    pub fn validated(mut self) -> Result<Self, String> {
        self.username = self.username.trim().to_owned();
        self.tqsl_path = self.tqsl_path.trim().to_owned();
        self.station_location = self.station_location.trim().to_owned();
        self.upload_callsign = self.upload_callsign.trim().to_ascii_uppercase();
        if !self.upload_callsign.is_empty() {
            crate::validate::callsign(&self.upload_callsign)?;
        }
        self.upload_since = match self.upload_since.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(d) => Some(crate::validate::date(d)?),
        };
        if self.auto_upload && self.station_location.is_empty() {
            return Err("choose the TQSL Station Location before switching upload on".into());
        }
        if (self.auto_download || self.auto_upload) && self.username.is_empty() {
            return Err("enter your LoTW username first".into());
        }
        Ok(self)
    }
}

/// A QSO newly confirmed by a download.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewConfirmation {
    pub id: i64,
    pub callsign: String,
    pub qso_date: String,
    pub band: Option<String>,
    pub mode: String,
    pub country: Option<String>,
}

/// What a download of confirmations (from LoTW or eQSL) did.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct QslDownloadReport {
    /// QSL records LoTW sent.
    pub records: u64,
    /// QSOs newly marked confirmed.
    pub confirmed: u64,
    /// QSOs that were already marked.
    pub already: u64,
    /// Records with no matching QSO in the log (nothing is added to the log).
    pub not_in_log: u64,
    /// Records that couldn't be read.
    pub invalid: u64,
    /// QSOs that gained details from the service (grid, state, zones, IOTA...).
    pub details_added: u64,
    /// The newly confirmed QSOs, newest first (at most 200).
    pub new: Vec<NewConfirmation>,
    /// Records that matched nothing, for checking (at most 50): `CALL BAND MODE DATE TIME`.
    pub unmatched: Vec<String>,
    /// When the run finished.
    pub at: String,
}

/// What an upload did.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct LotwUploadReport {
    /// QSOs given to TQSL.
    pub qsos: u64,
    /// QSOs marked as sent.
    pub marked_sent: u64,
    /// TQSL's exit code, if it ran.
    pub exit_code: Option<i32>,
    /// What happened, in words.
    pub message: String,
    /// The last lines TQSL wrote, for diagnosing problems.
    pub tqsl_output: Vec<String>,
    pub at: String,
}

/// How LoTW sync stands.
#[derive(Debug, Clone, Default, PartialEq, Serialize, ToSchema)]
pub struct LotwStatus {
    pub settings: LotwSettings,
    /// The TQSL program that would be used, if one was found.
    pub tqsl: Option<String>,
    /// QSOs waiting to be uploaded (from the upload start date, as the upload callsign).
    pub pending_upload: i64,
    /// QSOs uploaded to LoTW and not yet confirmed there.
    pub awaiting_confirmation: i64,
    /// QSOs confirmed on LoTW.
    pub confirmed: i64,
    /// `APP_LoTW_LASTQSL` from the last download: the next asks for QSLs since then.
    pub last_qsl: Option<String>,
    pub last_download: Option<QslDownloadReport>,
    pub last_upload: Option<LotwUploadReport>,
    /// The last problem, if the last run failed.
    pub last_error: Option<String>,
    /// A download or upload is running now.
    pub busy: bool,
}

/// The result of checking the LoTW login and TQSL.
#[derive(Debug, Clone, Default, PartialEq, Serialize, ToSchema)]
pub struct LotwTestResult {
    pub login_ok: bool,
    pub login_message: String,
    /// TQSL's version line, when it ran.
    pub tqsl_version: Option<String>,
    pub tqsl_message: String,
}

/// Reads a header field (`APP_LoTW_LASTQSL`) from ADIF text. ADIF field names are
/// case-insensitive.
pub fn header_field(text: &str, name: &str) -> Option<String> {
    let upper = text.to_ascii_uppercase();
    let eoh = upper.find("<EOH>")?;
    let tag = format!("<{}:", name.to_ascii_uppercase());
    let start = upper[..eoh].find(&tag)? + tag.len();
    let rest = &text[start..eoh];
    let close = rest.find('>')?;
    let len: usize = rest[..close].split(':').next()?.trim().parse().ok()?;
    let value: String = rest[close + 1..].chars().take(len).collect();
    Some(value.trim().to_owned())
}

/// Checks that LoTW answered with ADIF. LoTW reports a failed query (a wrong password, say)
/// as an HTML page with no ADIF header.
pub fn check_report(text: &str) -> Result<(), String> {
    if text.to_ascii_uppercase().contains("<EOH>") {
        return Ok(());
    }
    let lower = text.to_ascii_lowercase();
    if lower.contains("password") || lower.contains("username") || lower.contains("login") {
        Err("LoTW refused the username or password".into())
    } else if text.trim().is_empty() {
        Err("LoTW sent an empty reply".into())
    } else {
        let snippet: String = strip_tags(text).chars().take(160).collect();
        Err(format!("LoTW didn't send a report: {}", snippet.trim()))
    }
}

fn strip_tags(html: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in html.chars() {
        match c {
            '<' => inside = true,
            '>' => {
                inside = false;
                out.push(' ');
            }
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The fields of a QSL record (from LoTW, or an eQSL inbox) that matter for matching and
/// confirming.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LotwQsl {
    pub call: String,
    /// Lower case.
    pub band: Option<String>,
    pub mode: String,
    pub group: Option<ModeGroup>,
    /// `YYYY-MM-DD` and `HH:MM:SS`.
    pub date: String,
    pub time: String,
    pub confirmed: bool,
    /// `YYYY-MM-DD`.
    pub qsl_date: Option<String>,
    /// The callsign used on air at this end, when LoTW gives it.
    pub station_callsign: Option<String>,
    /// Details of the other station LoTW adds to confirmations.
    pub grid: Option<String>,
    pub state: Option<String>,
    pub county: Option<String>,
    pub iota: Option<String>,
    pub dxcc: Option<i64>,
    pub continent: Option<String>,
    pub cq_zone: Option<String>,
    pub itu_zone: Option<String>,
    pub credit_granted: Option<String>,
}

fn get<'a>(record: &'a AdifRecord, name: &str) -> Option<&'a str> {
    record
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.trim())
        .filter(|v| !v.is_empty())
}

fn adif_date(raw: &str) -> Option<String> {
    let d: String = raw.chars().filter(char::is_ascii_digit).collect();
    if d.len() < 8 {
        return None;
    }
    crate::validate::date(&format!("{}-{}-{}", &d[0..4], &d[4..6], &d[6..8])).ok()
}

fn adif_time(raw: &str) -> Option<String> {
    let d: String = raw.chars().filter(char::is_ascii_digit).collect();
    let t = match d.len() {
        4 => format!("{}:{}", &d[0..2], &d[2..4]),
        n if n >= 6 => format!("{}:{}:{}", &d[0..2], &d[2..4], &d[4..6]),
        _ => return None,
    };
    crate::validate::time(&t).ok()
}

impl LotwQsl {
    /// Reads one record, or `None` if it lacks what's needed to match it.
    pub fn from_record(record: &AdifRecord) -> Option<Self> {
        let up = |n: &str| get(record, n).map(str::to_ascii_uppercase);
        let call = up("CALL")?;
        let date = adif_date(get(record, "QSO_DATE")?)?;
        let time = adif_time(get(record, "TIME_ON")?)?;
        let mode = up("MODE").or_else(|| up("APP_LOTW_MODE"))?;
        let group = match up("APP_LOTW_MODEGROUP").as_deref() {
            Some("CW") => Some(ModeGroup::Cw),
            Some("PHONE") => Some(ModeGroup::Phone),
            Some("DATA") => Some(ModeGroup::Digital),
            _ => None,
        };
        Some(Self {
            call,
            band: get(record, "BAND").map(str::to_ascii_lowercase),
            group,
            mode,
            date,
            time,
            confirmed: up("QSL_RCVD").is_some_and(|v| v == "Y" || v == "V"),
            qsl_date: get(record, "QSLRDATE").and_then(adif_date),
            station_callsign: up("STATION_CALLSIGN").or_else(|| up("APP_LOTW_OWNCALL")),
            grid: get(record, "GRIDSQUARE").and_then(|g| crate::validate::grid(g).ok()),
            state: up("STATE"),
            county: get(record, "CNTY").map(str::to_owned),
            iota: up("IOTA"),
            dxcc: get(record, "DXCC").and_then(|d| d.parse().ok()),
            continent: up("CONT").and_then(|c| crate::validate::continent(&c).ok()),
            cq_zone: get(record, "CQZ").map(str::to_owned),
            itu_zone: get(record, "ITUZ").map(str::to_owned),
            credit_granted: get(record, "CREDIT_GRANTED").map(str::to_owned),
        })
    }

    /// The mode group LoTW matched on.
    pub fn mode_group(&self) -> ModeGroup {
        self.group.unwrap_or_else(|| ModeGroup::of(&self.mode))
    }
}

/// How far apart a logged QSO and a LoTW record may be and still be the same QSO. LoTW
/// itself matches within 30 minutes.
pub const MATCH_MINUTES: i64 = 30;

/// What a TQSL exit code means, and whether the QSOs given to it count as on LoTW now.
/// Codes 8 and 9 mean some or all were duplicates (already uploaded), which is fine.
pub fn tqsl_outcome(code: i32) -> (bool, &'static str) {
    match code {
        0 => (true, "signed and uploaded"),
        1 => (false, "cancelled"),
        2 => (false, "rejected by LoTW"),
        3 => (false, "unexpected response from the LoTW server"),
        4 => (
            false,
            "TQSL error (check the Station Location and callsign certificate)",
        ),
        5 => (false, "TQSL library error"),
        6 => (false, "TQSL couldn't open the file of QSOs"),
        7 => (false, "TQSL couldn't write its output file"),
        8 => (true, "nothing new: every QSO was already uploaded"),
        9 => (true, "uploaded; some QSOs were already on LoTW"),
        10 => (false, "TQSL command syntax error"),
        11 => (false, "TQSL couldn't reach LoTW (no network?)"),
        _ => (false, "TQSL failed"),
    }
}

/// Where TQSL is usually installed.
pub fn tqsl_candidates() -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    if cfg!(windows) {
        for var in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"] {
            if let Some(dir) = std::env::var_os(var) {
                let dir = std::path::PathBuf::from(dir);
                out.push(dir.join("TrustedQSL").join("tqsl.exe"));
                out.push(dir.join("Programs").join("TrustedQSL").join("tqsl.exe"));
            }
        }
    } else if cfg!(target_os = "macos") {
        out.push("/Applications/TrustedQSL/tqsl.app/Contents/MacOS/tqsl".into());
        out.push("/Applications/tqsl.app/Contents/MacOS/tqsl".into());
    } else {
        out.push("/usr/bin/tqsl".into());
        out.push("/usr/local/bin/tqsl".into());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adif;

    const REPORT: &str = "ARRL Logbook of the World Status Report\n\
        <PROGRAMID:4>LoTW\n<APP_LoTW_LASTQSL:19>2026-12-07 08:15:02\n<APP_LoTW_NUMREC:1>1\n<eoh>\n\
        <APP_LoTW_OWNCALL:6>ZL1OSC<STATION_CALLSIGN:6>ZL1OSC<CALL:4>K3RH<BAND:3>40M\
        <FREQ:8>7.076347<MODE:3>FT8<APP_LoTW_MODEGROUP:4>DATA<QSO_DATE:8>20261207\
        <TIME_ON:6>074630<QSL_RCVD:1>Y<QSLRDATE:8>20261207<DXCC:3>291<COUNTRY:24>UNITED STATES OF AMERICA\
        <PFX:2>K3<CONT:2>NA<CQZ:2>05<ITUZ:2>08<GRIDSQUARE:4>FN20<STATE:2>PA<CNTY:9>PA,CHESTER\
        <eor>\n";

    #[test]
    fn the_last_qsl_date_comes_from_the_header() {
        assert_eq!(
            header_field(REPORT, "APP_LoTW_LASTQSL").as_deref(),
            Some("2026-12-07 08:15:02")
        );
        assert_eq!(header_field(REPORT, "NOPE"), None);
    }

    #[test]
    fn a_record_is_read() {
        let parsed = adif::parse(REPORT.as_bytes()).unwrap();
        let q = LotwQsl::from_record(&parsed.records[0]).unwrap();
        assert_eq!(q.call, "K3RH");
        assert_eq!(q.band.as_deref(), Some("40m"));
        assert_eq!(q.mode_group(), ModeGroup::Digital);
        assert_eq!(
            (q.date.as_str(), q.time.as_str()),
            ("2026-12-07", "07:46:30")
        );
        assert!(q.confirmed);
        assert_eq!(q.qsl_date.as_deref(), Some("2026-12-07"));
        assert_eq!(q.station_callsign.as_deref(), Some("ZL1OSC"));
        assert_eq!(q.grid.as_deref(), Some("FN20"));
        assert_eq!(q.state.as_deref(), Some("PA"));
        assert_eq!(q.cq_zone.as_deref(), Some("05"));
        assert_eq!(q.continent.as_deref(), Some("NA"));
    }

    #[test]
    fn html_instead_of_adif_is_an_error() {
        assert!(check_report(REPORT).is_ok());
        let e = check_report("<html><body>Username/password incorrect</body></html>").unwrap_err();
        assert!(e.contains("password"), "{e}");
        let e = check_report("<html><body>Service unavailable</body></html>").unwrap_err();
        assert!(e.contains("Service unavailable"), "{e}");
    }

    #[test]
    fn duplicates_are_not_a_failure() {
        assert!(tqsl_outcome(0).0);
        assert!(tqsl_outcome(8).0);
        assert!(tqsl_outcome(9).0);
        assert!(!tqsl_outcome(11).0);
    }

    #[test]
    fn settings_are_checked() {
        let input = LotwSettingsInput {
            username: " zl1osc ".into(),
            auto_upload: true,
            ..Default::default()
        };
        assert!(
            input.clone().validated().is_err(),
            "needs a station location"
        );
        let ok = LotwSettingsInput {
            station_location: "Home".into(),
            upload_callsign: "zl1osc".into(),
            ..input
        }
        .validated()
        .unwrap();
        assert_eq!(ok.username, "zl1osc");
        assert_eq!(ok.upload_callsign, "ZL1OSC");
    }
}
