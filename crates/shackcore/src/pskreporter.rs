//! PSK Reporter: who has heard this station.
//!
//! Receivers running WSJT-X, WS, JTDX, fldigi and the like report every station they decode
//! to pskreporter.info (Philip Gladstone). The live feed at `mqtt.pskreporter.info`
//! (Tom Fanning, M0LTE) republishes each report as it arrives, on an MQTT topic of the form
//!
//! ```text
//! pskr/filter/v2/{band}/{mode}/{sender}/{receiver}/{sender grid}/{receiver grid}/{sender country}/{receiver country}
//! ```
//!
//! with a small JSON body. The Shack Server subscribes to the reports of its own station's
//! signal (see [`topic_for_sender`]) and plots the receivers on the map. This module holds the
//! network-free parts: the settings, a report, and reading the feed's JSON.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::geo::Position;
use crate::spot::band_for_khz;
use crate::validate;

/// Where the live feed is, unless the server is told otherwise.
pub const DEFAULT_BROKER: &str = "mqtt.pskreporter.info:1883";

/// The credit PSK Reporter and the live feed ask for wherever the data is shown.
pub const CREDIT: &str = "Data from PSK Reporter by Philip Gladstone. Live spots from mqtt.pskreporter.info by Tom Fanning M0LTE.";

/// The longest the server keeps reports, in minutes.
pub const KEEP_MINUTES: u32 = 120;

/// Whether to follow PSK Reporter.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PskReporterSettings {
    /// Receive live reports of this station's signal (by its station callsign).
    pub enabled: bool,
}

/// One station's report of hearing this station.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct PskReport {
    /// The feed's sequence number, unique to each report.
    pub sequence: u64,
    /// When the receiver reported it, ISO 8601 UTC (`2026-12-04T03:12:45Z`).
    pub time: String,
    /// The same moment in seconds since 1970, for sorting and ageing.
    pub unix: i64,
    /// The transmitted frequency in hertz.
    pub frequency_hz: Option<u64>,
    /// For example `20m`.
    pub band: Option<String>,
    /// For example `FT8`.
    pub mode: Option<String>,
    /// Signal-to-noise ratio in dB, as the receiver measured it.
    pub snr: Option<i32>,
    /// The station heard (this station).
    pub sender: String,
    /// The locator the sender was sending, if any.
    pub sender_grid: Option<String>,
    /// The station that heard it.
    pub receiver: String,
    /// The receiver's locator.
    pub receiver_grid: Option<String>,
    /// The receiver's ADIF DXCC entity number, as PSK Reporter has it.
    pub receiver_dxcc: Option<u32>,
    /// The receiver's country, from the loaded Country Files data. Filled in by the server.
    pub country: Option<String>,
    /// Where the receiver is: its locator, or the middle of its country. Filled in by the
    /// server.
    pub position: Option<Position>,
}

/// The state of the server's link to the feed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PskLinkState {
    /// Switched off in the settings.
    Off,
    /// Switched on, but there's no station callsign to follow.
    NoCallsign,
    Connecting,
    Connected,
    /// The connection failed or dropped; trying again shortly.
    Retrying,
}

/// How the link to the feed stands, and what has come through it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct PskReporterStatus {
    pub state: PskLinkState,
    /// The callsign whose reports are followed.
    pub callsign: Option<String>,
    /// What went wrong, when retrying.
    pub message: Option<String>,
    /// Reports held (from the last two hours).
    pub reports: usize,
    /// When the latest report arrived, ISO 8601 UTC.
    pub last_report: Option<String>,
    /// The credit to show with the data.
    pub credit: String,
}

/// The callsign as it appears in a topic: upper case, with `/` written as `.` (a topic uses
/// `/` between its parts).
pub fn topic_callsign(call: &str) -> String {
    call.trim().to_ascii_uppercase().replace('/', ".")
}

/// The subscription for every report of `call`'s signal, on any band or mode.
pub fn topic_for_sender(call: &str) -> String {
    format!("pskr/filter/v2/+/+/{}/#", topic_callsign(call))
}

/// The feed's JSON body.
#[derive(Deserialize)]
struct Payload {
    sq: u64,
    t: i64,
    f: Option<u64>,
    b: Option<String>,
    md: Option<String>,
    rp: Option<i32>,
    sc: String,
    sl: Option<String>,
    rc: String,
    rl: Option<String>,
    ra: Option<u32>,
}

/// Reads one report from the feed. Fields the feed sends that aren't needed are ignored, and
/// so are locators that aren't Maidenhead locators.
pub fn parse_report(json: &[u8]) -> Result<PskReport, String> {
    let p: Payload = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    let text = |s: Option<String>| s.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
    let locator = |s: Option<String>| text(s).and_then(|g| validate::grid(&g).ok());
    let band = text(p.b).map(|b| b.to_ascii_lowercase()).or_else(|| {
        p.f.and_then(|hz| band_for_khz(hz as f64 / 1000.0))
            .map(str::to_owned)
    });
    let (sender, receiver) = (
        p.sc.trim().to_ascii_uppercase(),
        p.rc.trim().to_ascii_uppercase(),
    );
    if sender.is_empty() || receiver.is_empty() {
        return Err("a report needs a sender and a receiver".into());
    }
    Ok(PskReport {
        sequence: p.sq,
        time: iso_utc(p.t),
        unix: p.t,
        frequency_hz: p.f,
        band,
        mode: text(p.md).map(|m| m.to_ascii_uppercase()),
        snr: p.rp,
        sender,
        sender_grid: locator(p.sl),
        receiver,
        receiver_grid: locator(p.rl),
        receiver_dxcc: p.ra.filter(|&n| n > 0),
        country: None,
        position: None,
    })
}

/// Seconds since 1970 as ISO 8601 UTC, such as `2026-12-04T03:12:45Z`.
pub fn iso_utc(secs: i64) -> String {
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Howard Hinnant's days-to-civil algorithm.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"sq":30142870791,"f":21074653,"md":"FT8","rp":-5,"t":1662407712,
        "t_tx":1662407697,"b":"15m","sc":"ZL2CH","sl":"RE68hs","rc":"SP2EWQ","rl":"JO93fn42",
        "sa":170,"ra":269}"#;

    #[test]
    fn reads_a_report() {
        let r = parse_report(SAMPLE.as_bytes()).unwrap();
        assert_eq!(r.sequence, 30_142_870_791);
        assert_eq!(r.time, "2022-09-05T19:55:12Z");
        assert_eq!(
            (r.band.as_deref(), r.mode.as_deref(), r.snr),
            (Some("15m"), Some("FT8"), Some(-5))
        );
        assert_eq!(r.frequency_hz, Some(21_074_653));
        assert_eq!(
            (r.sender.as_str(), r.receiver.as_str()),
            ("ZL2CH", "SP2EWQ")
        );
        assert_eq!(r.sender_grid.as_deref(), Some("RE68hs"));
        assert_eq!(r.receiver_grid.as_deref(), Some("JO93fn42"));
        assert_eq!(r.receiver_dxcc, Some(269));
    }

    #[test]
    fn copes_with_missing_and_odd_fields() {
        let r = parse_report(
            br#"{"sq":1,"t":0,"f":7074000,"sc":"zl2ch","rc":" k1abc ","rl":"x","ra":0}"#,
        )
        .unwrap();
        assert_eq!(r.band.as_deref(), Some("40m"), "band from the frequency");
        assert_eq!(r.receiver, "K1ABC");
        assert_eq!(
            (r.receiver_grid, r.receiver_dxcc, r.mode, r.snr),
            (None, None, None, None)
        );
        assert_eq!(r.time, "1970-01-01T00:00:00Z");
        assert!(parse_report(br#"{"sq":1,"t":0,"sc":"ZL2CH","rc":""}"#).is_err());
        assert!(parse_report(b"not json").is_err());
    }

    #[test]
    fn topics_write_slashes_as_dots() {
        assert_eq!(topic_for_sender("zl2ch"), "pskr/filter/v2/+/+/ZL2CH/#");
        assert_eq!(
            topic_for_sender("F/M0LTE/P"),
            "pskr/filter/v2/+/+/F.M0LTE.P/#"
        );
    }

    #[test]
    fn dates_are_right_across_leap_years() {
        assert_eq!(iso_utc(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(iso_utc(1_796_349_125), "2026-12-04T01:52:05Z");
    }
}
