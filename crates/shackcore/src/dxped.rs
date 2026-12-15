//! DXpeditions: which are announced, which are on the air now, and where they are being heard.
//!
//! Two kinds of data meet here.
//!
//! **Who is out there.** NG3K's *Announced DX Operations* (Bill Feidt, NG3K) lists DX
//! operations from less common entities with their dates, QSL route and a line of notes; it is
//! read from its RSS feed ([`parse_ng3k_rss`]). Club Log (Michael Wells, G7VJR) lists every log
//! marked as an expedition with the time of its latest QSO ([`parse_clublog_expeditions`]),
//! which shows an operation is on the air even when nobody announced it, and its Live Streams
//! ([`parse_clublog_livestreams`]) name the operations uploading QSOs as they are made. The
//! operator can add calls by hand and hide ones they don't care about ([`ManualEntry`]).
//! [`build_directory`] merges all of this into one list and decides which operations are
//! followed.
//!
//! **What they are doing.** Every report of a followed call — a cluster spot, a Reverse Beacon
//! Network skimmer, a PSK Reporter reception report, or a decode in this station's own WSJT-X —
//! becomes a [`Sighting`]. The [`ActivityStore`] keeps three hours of them, and [`summarise`]
//! turns those within the chosen window (15 minutes, 30 minutes, an hour…) into one
//! [`ActivityRow`] per call, band and mode: the frequency, when it was last heard, who heard it
//! and where, and whether this station heard it itself. Only what was actually reported in the
//! window is shown: an announcement on its own never makes a row.
//!
//! The server fills in each row's [`BandForecast`] from the built-in propagation model, for the
//! path from the DXpedition to this station on that band.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::ionosphere::distance_km;
use crate::ionosphere::predict::Mode;
use crate::pskreporter::iso_utc;

/// NG3K's RSS feed of the ADXO table.
pub const NG3K_RSS_URL: &str = "https://www.ng3k.com/adxo.xml";
/// Club Log's list of expedition logs and their latest QSOs.
pub const CLUBLOG_EXPEDITIONS_URL: &str = "https://clublog.org/expeditions.php?api=1";
/// Club Log's last 50 active Live Streams.
pub const CLUBLOG_LIVESTREAMS_URL: &str = "https://clublog.org/livestreams.php?api=1";

/// The credit shown with the list.
pub const CREDIT: &str = "Announcements from NG3K's Announced DX Operations (W.B. Feidt, NG3K). \
Expedition activity and Live Streams from Club Log (G7VJR). Skimmer spots from the Reverse \
Beacon Network. Reception reports from PSK Reporter (Philip Gladstone) via mqtt.pskreporter.info \
(Tom Fanning, M0LTE).";

/// How long sightings are kept (seconds): the longest window offered.
pub const KEEP_SECONDS: i64 = 3 * 3600;
/// The most sightings kept for one call; the oldest go first. A big operation on FT8 can be
/// reported many times a second.
pub const MAX_PER_CALL: usize = 20_000;
/// A Club Log expedition whose latest QSO is newer than this (seconds) counts as on the air,
/// whether or not it was announced.
pub const CLUBLOG_RECENT: i64 = 36 * 3600;
/// Days after an announced end date an operation is still followed: operations often run
/// late, and the dates are local.
pub const END_GRACE_DAYS: i64 = 1;
/// Spots with no mode join a row of the same call and band within this many kHz.
const SAME_SIGNAL_KHZ: f64 = 3.0;

// ---------------------------------------------------------------------------------------------
// Dates

/// Days since 1970-01-01 for a civil date (Howard Hinnant's algorithm).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `YYYY-MM-DD HH:MM[:SS]` (or with a `T`, and an optional `Z`) as seconds since 1970, UTC.
pub fn parse_utc(text: &str) -> Option<i64> {
    let t = text.trim();
    let y: i64 = t.get(0..4)?.parse().ok()?;
    let m: i64 = t.get(5..7)?.parse().ok()?;
    let d: i64 = t.get(8..10)?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let (h, min, s) = match t.get(11..) {
        None | Some("") => (0, 0, 0),
        Some(_) => (
            t.get(11..13)?.parse::<i64>().ok()?,
            t.get(14..16)?.parse::<i64>().ok()?,
            t.get(17..19)
                .and_then(|s| s.parse::<i64>().ok())
                .unwrap_or(0),
        ),
    };
    Some(days_from_civil(y, m, d) * 86_400 + h * 3600 + min * 60 + s)
}

fn month_number(word: &str) -> Option<i64> {
    const MONTHS: [&str; 12] = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let w = word.trim().to_ascii_lowercase();
    MONTHS
        .iter()
        .position(|m| w.starts_with(m))
        .map(|i| i as i64 + 1)
}

/// One end of a date range as written: `Oct 25`, `25`, `Oct 25, 2026` or `25, 2026`.
fn date_part(text: &str) -> Option<(Option<i64>, i64, Option<i64>)> {
    let (md, year) = match text.split_once(',') {
        Some((md, y)) => (md, Some(y.trim().parse::<i64>().ok()?)),
        None => (text, None),
    };
    let words: Vec<&str> = md.split_whitespace().collect();
    let (month, day) = match words.as_slice() {
        [m, d] => (Some(month_number(m)?), d.parse().ok()?),
        [d] => (None, d.parse().ok()?),
        _ => return None,
    };
    (1..=31).contains(&day).then_some((month, day, year))
}

fn ymd(y: i64, m: i64, d: i64) -> String {
    format!("{y:04}-{m:02}-{d:02}")
}

/// Reads NG3K's date ranges: `Oct 25-Dec 20, 2026`, `Dec 10-16, 2026`,
/// `Nov 26, 2026-Jan 6, 2027`, `Dec 28-Jan 5, 2027` and a single `Dec 12, 2026`. Gives the
/// first and last days as `YYYY-MM-DD`.
pub fn parse_date_range(text: &str) -> Option<(String, String)> {
    let text = text.replace(['\u{2013}', '\u{2014}'], "-");
    let text = text.trim();
    let Some((left, right)) = text.split_once('-') else {
        let (m, d, y) = date_part(text)?;
        let s = ymd(y?, m?, d);
        return Some((s.clone(), s));
    };
    let (lm, ld, ly) = date_part(left)?;
    let (rm, rd, ry) = date_part(right)?;
    let lm = lm?;
    let ry = ry.or(ly)?;
    let rm = rm.unwrap_or(lm);
    let ly = ly.unwrap_or(if lm > rm { ry - 1 } else { ry });
    Some((ymd(ly, lm, ld), ymd(ry, rm, rd)))
}

// ---------------------------------------------------------------------------------------------
// Announcements

/// An operation as an announcement lists it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Announced {
    pub call: String,
    /// The DXCC entity, as the announcement names it.
    pub entity: Option<String>,
    /// First and last days, `YYYY-MM-DD`.
    pub start: Option<String>,
    pub end: Option<String>,
    pub qsl: Option<String>,
    /// The notes: operators, place, bands, modes.
    pub info: Option<String>,
    /// More about it: usually its QRZ.com page or its own web site.
    pub link: Option<String>,
    /// The bulletin NG3K had it from, and when (`TDDX (Oct 30, 2026)`).
    pub reported_by: Option<String>,
}

fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';').filter(|&e| e <= 10) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let name = &rest[1..end];
        let ch = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ => name
                .strip_prefix("#x")
                .or_else(|| name.strip_prefix("#X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| name.strip_prefix('#').and_then(|n| n.parse().ok()))
                .and_then(char::from_u32),
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Markup removed, entities decoded, spaces squeezed, line breaks kept.
fn plain(text: &str) -> String {
    let text = text.replace("<![CDATA[", "").replace("]]>", "");
    let text = text
        .replace("<br>", "\n")
        .replace("<br/>", "\n")
        .replace("<br />", "\n")
        .replace("<BR>", "\n");
    let mut out = String::new();
    let mut in_tag = false;
    for c in text.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    // Feeds sometimes escape their markup twice.
    let decoded = decode_entities(&out);
    let decoded = if decoded.contains('<') && decoded != out {
        plain(&decoded)
    } else {
        decoded
    };
    decoded
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_owned()
}

fn element<'a>(item: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}");
    let start = item.find(&open)?;
    let after = &item[start + open.len()..];
    let body_start = after.find('>')? + 1;
    let body = &after[body_start..];
    let end = body.find(&format!("</{name}>"))?;
    Some(&body[..end])
}

fn some_text(s: &str) -> Option<String> {
    let s = s.trim().trim_end_matches("--").trim();
    (!s.is_empty()).then(|| s.to_owned())
}

/// Normalises a callsign as announced or spotted: upper case, no spaces.
pub fn normalise_call(call: &str) -> String {
    call.trim()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_ascii_uppercase()
}

/// Reads NG3K's ADXO RSS feed. Each item's title is
/// `Entity: Oct 25-Dec 20, 2026 -- 5R8IC -- QSL via: LoTW`, and its description repeats the
/// fields, one a line, ending with the source and the notes (`By F6ICX fm Ste Marie I…`).
/// Items that can't be read are skipped. Where an item names more than one call
/// (`5X7W, 5X1Q`), each gets an entry.
pub fn parse_ng3k_rss(xml: &str) -> Vec<Announced> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<item") {
        let after = &rest[start..];
        let Some(end) = after.find("</item>") else {
            break;
        };
        let item = &after[..end];
        rest = &after[end + 7..];
        let Some(title) = element(item, "title").map(plain) else {
            continue;
        };
        let parts: Vec<&str> = title.split(" -- ").map(str::trim).collect();
        if parts.len() < 2 {
            continue;
        }
        let (entity, dates) = match parts[0].split_once(": ") {
            Some((e, d)) => (some_text(e), parse_date_range(d)),
            None => (None, parse_date_range(parts[0])),
        };
        let qsl = parts
            .iter()
            .skip(2)
            .find_map(|p| {
                p.strip_prefix("QSL via:")
                    .or_else(|| p.strip_prefix("QSL:"))
            })
            .and_then(some_text);
        let description = element(item, "description").map(plain).unwrap_or_default();
        let lines: Vec<&str> = description
            .split('\n')
            .flat_map(|l| l.split(" --"))
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        let reported_by = lines
            .iter()
            .find_map(|l| l.strip_prefix("Source:"))
            .and_then(some_text);
        let info = lines
            .iter()
            .position(|l| l.starts_with("By ") || l.starts_with("by "))
            .map(|i| lines[i..].join(" "))
            .or_else(|| {
                lines
                    .last()
                    .filter(|l| !l.starts_with("Source:") && !l.starts_with("QSL"))
                    .map(|l| (*l).to_owned())
            })
            .and_then(|s| some_text(&s));
        let link = element(item, "link").map(plain).and_then(|s| some_text(&s));
        for call in parts[1].split([',', '&']).map(normalise_call) {
            if !call.chars().any(|c| c.is_ascii_digit()) || call.len() < 3 || call.len() > 16 {
                continue;
            }
            out.push(Announced {
                call,
                entity: entity.clone(),
                start: dates.as_ref().map(|d| d.0.clone()),
                end: dates.as_ref().map(|d| d.1.clone()),
                qsl: qsl.clone(),
                info: info.clone(),
                link: link.clone(),
                reported_by: reported_by.clone(),
            });
        }
    }
    out
}

/// An expedition log in Club Log, with its latest QSO.
#[derive(Debug, Clone, PartialEq)]
pub struct ClublogExpedition {
    pub call: String,
    /// The latest QSO in the log (seconds since 1970, UTC).
    pub last_qso: i64,
    pub qsos: u64,
}

fn json_text(v: &serde_json::Value) -> Option<String> {
    match v {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Reads Club Log's expedition list: `[["3G0YM","2026-12-09 01:53:00","6827"], …]`.
pub fn parse_clublog_expeditions(json: &str) -> Result<Vec<ClublogExpedition>, String> {
    let rows: Vec<Vec<serde_json::Value>> =
        serde_json::from_str(json).map_err(|e| format!("Club Log's expedition list: {e}"))?;
    Ok(rows
        .iter()
        .filter_map(|r| {
            let call = normalise_call(&json_text(r.first()?)?);
            let last_qso = parse_utc(&json_text(r.get(1)?)?)?;
            let qsos = r
                .get(2)
                .and_then(json_text)
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
            (!call.is_empty()).then_some(ClublogExpedition {
                call,
                last_qso,
                qsos,
            })
        })
        .collect())
}

/// A Club Log Live Stream: a log uploading QSOs as they are made.
#[derive(Debug, Clone, PartialEq)]
pub struct Livestream {
    pub call: String,
    /// The latest activity (seconds since 1970, UTC).
    pub last: i64,
    pub url: String,
}

/// Reads Club Log's Live Streams list:
/// `[["5X7W","286","2026-12-11 20:29","https:\/\/clublog.org\/livestream\/5X7W"], …]`.
pub fn parse_clublog_livestreams(json: &str) -> Result<Vec<Livestream>, String> {
    let rows: Vec<Vec<serde_json::Value>> =
        serde_json::from_str(json).map_err(|e| format!("Club Log's Live Streams: {e}"))?;
    Ok(rows
        .iter()
        .filter_map(|r| {
            let call = normalise_call(&json_text(r.first()?)?);
            let last = parse_utc(&json_text(r.get(2)?)?)?;
            let url = r
                .get(3)
                .and_then(json_text)
                .unwrap_or_else(|| format!("https://clublog.org/livestream/{call}"));
            Some(Livestream { call, last, url })
        })
        .collect())
}

// ---------------------------------------------------------------------------------------------
// The directory

/// A call the operator added or hid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ManualEntry {
    pub call: String,
    pub entity: Option<String>,
    /// First and last days (`YYYY-MM-DD`); with neither, the call is followed until removed.
    pub start: Option<String>,
    pub end: Option<String>,
    pub note: Option<String>,
    /// Hidden: never followed or listed as on now, even when announced.
    #[serde(default)]
    pub hidden: bool,
}

/// Where an operation stands today.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum DxpedState {
    /// Within its dates, active in Club Log in the last day and a half, or added by hand.
    OnNow,
    /// Announced for later.
    Upcoming,
    /// Its dates have passed.
    Ended,
}

/// One operation in the directory, from every source that mentions it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Dxpedition {
    pub call: String,
    pub entity: Option<String>,
    pub start: Option<String>,
    pub end: Option<String>,
    pub qsl: Option<String>,
    pub info: Option<String>,
    pub link: Option<String>,
    pub reported_by: Option<String>,
    /// The latest QSO in its Club Log expedition log (ISO 8601 UTC), and how many QSOs it holds.
    pub clublog_last_qso: Option<String>,
    pub clublog_qsos: Option<u64>,
    /// Its Club Log Live Stream, when it has been active recently.
    pub livestream: Option<String>,
    /// Where it came from: `ng3k`, `clublog`, `manual`.
    pub sources: Vec<String>,
    pub state: DxpedState,
    /// Hidden by the operator.
    pub hidden: bool,
    /// Its reports are being collected: on now and not hidden.
    pub followed: bool,
}

/// Merges the announcements, Club Log's lists and the operator's own entries into one list,
/// on now first, then upcoming by start date. `now` is seconds since 1970.
///
/// An operation is on now when today falls within its dates (allowing a day's grace at the
/// end), when its Club Log expedition log has a QSO from the last 36 hours, or when the
/// operator added it with no dates. Club Log expeditions that nobody announced are listed only
/// while they are on now: the list holds a thousand logs, most of them long finished.
pub fn build_directory(
    announced: &[Announced],
    clublog: &[ClublogExpedition],
    livestreams: &[Livestream],
    manual: &[ManualEntry],
    now: i64,
) -> Vec<Dxpedition> {
    let today = iso_utc(now)[..10].to_owned();
    let grace_end = |end: &str| -> bool {
        parse_utc(end)
            .map(|e| now < e + (1 + END_GRACE_DAYS) * 86_400)
            .unwrap_or(false)
    };
    let mut by_call: BTreeMap<String, Dxpedition> = BTreeMap::new();
    let blank = |call: &str| Dxpedition {
        call: call.to_owned(),
        entity: None,
        start: None,
        end: None,
        qsl: None,
        info: None,
        link: None,
        reported_by: None,
        clublog_last_qso: None,
        clublog_qsos: None,
        livestream: None,
        sources: vec![],
        state: DxpedState::Upcoming,
        hidden: false,
        followed: false,
    };
    for a in announced {
        let d = by_call
            .entry(a.call.clone())
            .or_insert_with(|| blank(&a.call));
        // The first announcement of a call wins; a later one only fills gaps.
        d.entity = d.entity.take().or(a.entity.clone());
        d.start = d.start.take().or(a.start.clone());
        d.end = d.end.take().or(a.end.clone());
        d.qsl = d.qsl.take().or(a.qsl.clone());
        d.info = d.info.take().or(a.info.clone());
        d.link = d.link.take().or(a.link.clone());
        d.reported_by = d.reported_by.take().or(a.reported_by.clone());
        if !d.sources.iter().any(|s| s == "ng3k") {
            d.sources.push("ng3k".into());
        }
    }
    for m in manual {
        let call = normalise_call(&m.call);
        let d = by_call.entry(call.clone()).or_insert_with(|| blank(&call));
        // The operator's own dates and entity override an announcement's.
        if m.entity.is_some() {
            d.entity = m.entity.clone();
        }
        if m.start.is_some() || m.end.is_some() {
            d.start = m.start.clone();
            d.end = m.end.clone();
        }
        if let Some(n) = &m.note {
            d.info = Some(match &d.info {
                Some(i) => format!("{n} — {i}"),
                None => n.clone(),
            });
        }
        d.hidden = m.hidden;
        if !m.hidden {
            d.sources.push("manual".into());
        }
    }
    let recent: HashMap<&str, &ClublogExpedition> =
        clublog.iter().map(|c| (c.call.as_str(), c)).collect();
    for c in clublog {
        let fresh = now - c.last_qso <= CLUBLOG_RECENT && c.last_qso <= now + 3600;
        if fresh && !by_call.contains_key(&c.call) {
            by_call.insert(c.call.clone(), blank(&c.call));
        }
    }
    let streams: HashMap<&str, &Livestream> =
        livestreams.iter().map(|l| (l.call.as_str(), l)).collect();
    let manual_calls: HashSet<String> = manual
        .iter()
        .filter(|m| !m.hidden)
        .map(|m| normalise_call(&m.call))
        .collect();

    let mut out: Vec<Dxpedition> = by_call
        .into_values()
        .map(|mut d| {
            let mut clublog_on = false;
            if let Some(c) = recent.get(d.call.as_str()) {
                d.clublog_last_qso = Some(iso_utc(c.last_qso));
                d.clublog_qsos = Some(c.qsos);
                clublog_on = now - c.last_qso <= CLUBLOG_RECENT && c.last_qso <= now + 3600;
                if !d.sources.iter().any(|s| s == "clublog") {
                    d.sources.push("clublog".into());
                }
            }
            if let Some(l) = streams.get(d.call.as_str()) {
                d.livestream = Some(l.url.clone());
            }
            let dated_on = match (&d.start, &d.end) {
                (Some(s), Some(e)) => s.as_str() <= today.as_str() && grace_end(e),
                (Some(s), None) => s.as_str() <= today.as_str(),
                (None, Some(e)) => grace_end(e),
                (None, None) => manual_calls.contains(&d.call),
            };
            let started = d.start.as_deref().is_none_or(|s| s <= today.as_str());
            d.state = if dated_on || (clublog_on && started) || (clublog_on && d.start.is_none()) {
                DxpedState::OnNow
            } else if d.start.as_deref().is_some_and(|s| s > today.as_str()) {
                DxpedState::Upcoming
            } else {
                DxpedState::Ended
            };
            d.followed = d.state == DxpedState::OnNow && !d.hidden;
            d
        })
        // Club Log logs nobody announced, once they go quiet, and finished operations, are
        // dropped; hidden ones are kept so they can be shown again.
        .filter(|d| {
            d.hidden || d.state != DxpedState::Ended || d.sources.iter().any(|s| s == "manual")
        })
        .filter(|d| d.hidden || !d.sources.is_empty())
        .collect();
    out.sort_by(|a, b| {
        let rank = |d: &Dxpedition| match d.state {
            DxpedState::OnNow => 0,
            DxpedState::Upcoming => 1,
            DxpedState::Ended => 2,
        };
        rank(a)
            .cmp(&rank(b))
            .then_with(|| a.start.cmp(&b.start))
            .then_with(|| a.call.cmp(&b.call))
    });
    out
}

/// The call a report should count for, when it is for one of `followed`: the call itself, or
/// the call without a portable ending (`/P`, `/M`, `/QRP`, `/MM`, `/AM`, `/A`, or a digit).
pub fn followed_call<'a>(reported: &str, followed: &'a HashSet<String>) -> Option<&'a String> {
    let call = normalise_call(reported);
    let call = call.split('-').next().unwrap_or(&call).to_owned();
    if let Some(c) = followed.get(&call) {
        return Some(c);
    }
    let (base, tail) = call.rsplit_once('/')?;
    let portable = matches!(tail, "P" | "M" | "MM" | "AM" | "QRP" | "A")
        || (tail.len() == 1 && tail.chars().all(|c| c.is_ascii_digit()));
    if portable { followed.get(base) } else { None }
}

// ---------------------------------------------------------------------------------------------
// Activity

/// Where a report came from.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum SightingSource {
    /// This station's own WSJT-X decoded it: heard here.
    Local,
    /// A DX cluster spot from a human.
    Cluster,
    /// A Reverse Beacon Network skimmer (CW, RTTY, FT8).
    Rbn,
    /// A PSK Reporter reception report.
    Pskreporter,
}

impl SightingSource {
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "local" | "wsjtx" | "here" => Some(Self::Local),
            "cluster" => Some(Self::Cluster),
            "rbn" | "skimmer" => Some(Self::Rbn),
            "pskreporter" | "psk" => Some(Self::Pskreporter),
            _ => None,
        }
    }
}

/// One report of a followed call.
#[derive(Debug, Clone, PartialEq)]
pub struct Sighting {
    /// The followed call it counts for.
    pub call: String,
    /// As reported (`VP8TAA/P`).
    pub reported_as: String,
    pub band: String,
    /// As in [`mode_key`]: `CW`, `SSB`, `FT8`, `FT4`, `RTTY`…; `None` when not known.
    pub mode: Option<String>,
    pub freq_khz: Option<f64>,
    pub unix: i64,
    pub source: SightingSource,
    /// Who heard it (the spotter or receiver), without any `-#` or SSID.
    pub heard_by: Option<String>,
    /// Where the hearer is.
    pub heard_at: Option<(f64, f64)>,
    /// The hearer's continent (`EU`, `NA`, `OC`…).
    pub continent: Option<String>,
    pub snr: Option<i32>,
    /// The locator the DXpedition sent, if any (FT8 calls carry one).
    pub dx_grid: Option<String>,
    /// A message in the cluster spot's comment (`UP 2`, `QSX 14.195`).
    pub comment: Option<String>,
}

/// The modes as rows group them. Phone modes become `SSB`; unknown names are kept.
pub fn mode_key(mode: &str) -> Option<String> {
    let m = mode.trim().to_ascii_uppercase();
    let key = match m.as_str() {
        "" | "?" => return None,
        "USB" | "LSB" | "SSB" | "PH" | "PHONE" | "AM" | "FM" => "SSB",
        "~" | "FT8" | "SUPERFOX" | "SFOX" => "FT8",
        "+" | "FT4" => "FT4",
        "CW" | "A1A" => "CW",
        "RTTY" | "RY" => "RTTY",
        other => return Some(other.to_owned()),
    };
    Some(key.to_owned())
}

/// The forecast mode closest to a row's mode: the weak-signal digital modes as FT8, CW and
/// RTTY by ear-or-machine as CW, everything else (and unknown) as SSB, which is the most
/// demanding and so never promises too much.
pub fn forecast_mode(mode: Option<&str>) -> Mode {
    match mode.map(str::to_ascii_uppercase).as_deref() {
        Some("FT8" | "FT4" | "JS8" | "Q65" | "MSK144" | "WSPR" | "JT65" | "JT9" | "FST4") => {
            Mode::Ft8
        }
        Some("CW" | "RTTY") => Mode::Cw,
        _ => Mode::Ssb,
    }
}

/// The sightings of followed calls, kept for three hours.
#[derive(Debug, Default)]
pub struct ActivityStore {
    by_call: HashMap<String, VecDeque<Sighting>>,
}

impl ActivityStore {
    pub fn add(&mut self, s: Sighting) {
        let q = self.by_call.entry(s.call.clone()).or_default();
        q.push_back(s);
        while q.len() > MAX_PER_CALL {
            q.pop_front();
        }
    }

    /// Drops what is older than [`KEEP_SECONDS`], and calls no longer followed.
    pub fn prune(&mut self, now: i64, followed: &HashSet<String>) {
        self.by_call.retain(|call, q| {
            q.retain(|s| now - s.unix <= KEEP_SECONDS);
            followed.contains(call) && !q.is_empty()
        });
    }

    pub fn len(&self) -> usize {
        self.by_call.values().map(VecDeque::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// When each call was last reported, by any source.
    pub fn last_heard(&self) -> HashMap<String, i64> {
        self.by_call
            .iter()
            .filter_map(|(c, q)| q.iter().map(|s| s.unix).max().map(|t| (c.clone(), t)))
            .collect()
    }

    pub fn sightings(&self) -> impl Iterator<Item = &Sighting> {
        self.by_call.values().flatten()
    }
}

/// What to show.
#[derive(Debug, Clone, PartialEq)]
pub struct ActivityQuery {
    /// The window, in minutes back from now.
    pub minutes: u32,
    /// Only these bands (lower case, `20m`); all when empty.
    pub bands: Vec<String>,
    /// Only these modes, as [`mode_key`] gives them, or the groups `CW`, `PHONE`, `DIGITAL`;
    /// all when empty.
    pub modes: Vec<String>,
    /// Only these sources; all when empty.
    pub sources: Vec<SightingSource>,
    /// Only this call; all when `None`.
    pub call: Option<String>,
}

impl Default for ActivityQuery {
    fn default() -> Self {
        Self {
            minutes: 30,
            bands: vec![],
            modes: vec![],
            sources: vec![],
            call: None,
        }
    }
}

/// How many reports came from one continent, and the best signal among them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ContinentReports {
    pub continent: String,
    pub reports: u32,
    /// Different stations hearing it.
    pub stations: u32,
    pub best_snr: Option<i32>,
}

/// The receiver nearest this station that heard the row's signal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct NearestHearer {
    pub call: String,
    /// From this station (km).
    pub km: f64,
    pub snr: Option<i32>,
    /// When (ISO 8601 UTC).
    pub time: String,
    pub source: SightingSource,
}

/// The built-in model's view of the path from the DXpedition to this station on the row's
/// band. Filled in by the server.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct BandForecast {
    pub mode: Mode,
    /// The chance (0 to 100 %) of a usable signal now.
    pub reliability: u8,
    /// The median signal-to-noise ratio now (dB in the mode's bandwidth), when below the MUF.
    pub snr: Option<f64>,
    /// The path's MUF now (MHz).
    pub muf: f64,
    /// The chance at each of the next six whole hours (UTC), for a short trend.
    pub next_hours: Vec<HourChance>,
    /// The best whole hour on this band in the 24 hours from now, and its chance.
    pub best_hour: Option<HourChance>,
    /// A greyline window on this band within the next 24 hours: when, and how much it lifts.
    pub greyline: Option<GreylineHint>,
    /// Short and long path distance (km) and the beam heading from this station (degrees).
    pub distance_km: f64,
    pub bearing: f64,
    /// Where the DXpedition was placed for the forecast: `grid` (a locator it sent) or
    /// `entity` (the middle of its DXCC entity).
    pub placed_by: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct HourChance {
    /// The hour, ISO 8601 UTC.
    pub time: String,
    pub reliability: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct GreylineHint {
    pub start: String,
    pub end: String,
    pub reliability: u8,
    pub reliability_without: u8,
}

/// One followed call heard on one band and mode within the window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ActivityRow {
    pub call: String,
    /// Other forms it was reported as (`VP8TAA/P`), if any.
    pub reported_as: Vec<String>,
    pub band: String,
    /// `CW`, `SSB`, `FT8`…; absent when only spots without a mode were seen.
    pub mode: Option<String>,
    /// The latest frequency reported (kHz).
    pub freq_khz: Option<f64>,
    /// The first and latest reports in the window (ISO 8601 UTC).
    pub first_heard: String,
    pub last_heard: String,
    /// Minutes since the latest report.
    pub age_minutes: u32,
    pub reports: u32,
    /// Different stations hearing it.
    pub hearers: u32,
    pub sources: Vec<SightingSource>,
    /// This station's own WSJT-X decoded it in the window.
    pub heard_here: bool,
    /// The best signal reported in the window, and the best this station decoded.
    pub best_snr: Option<i32>,
    pub here_snr: Option<i32>,
    /// Where it is being heard: continents, most reports first.
    pub continents: Vec<ContinentReports>,
    /// The hearer nearest this station, when hearers' positions and the station's are known.
    pub nearest: Option<NearestHearer>,
    /// The latest locator the DXpedition sent, if any.
    pub dx_grid: Option<String>,
    /// The latest cluster comment (`UP 2`, `QSX 7.165`), which often says where to call.
    pub comment: Option<String>,
    /// Filled in by the server.
    pub forecast: Option<BandForecast>,
}

fn mode_matches(mode: Option<&str>, wanted: &[String]) -> bool {
    if wanted.is_empty() {
        return true;
    }
    let Some(m) = mode else {
        return false;
    };
    let group = match m {
        "CW" => "CW",
        "SSB" => "PHONE",
        _ => "DIGITAL",
    };
    wanted
        .iter()
        .any(|w| w.eq_ignore_ascii_case(m) || w.eq_ignore_ascii_case(group))
}

/// Gathers the sightings within the window into rows: one per call, band and mode, newest
/// first. `station` is this station's position, for the nearest hearer.
///
/// Spots that give no mode join the row of the same call and band whose frequency is within
/// 3 kHz, when there is one, so a cluster spot of an FT8 Fox off the usual frequencies doesn't
/// make a row of its own.
pub fn summarise(
    store: &ActivityStore,
    q: &ActivityQuery,
    station: Option<(f64, f64)>,
    now: i64,
) -> Vec<ActivityRow> {
    let since = now - i64::from(q.minutes.clamp(1, 180)) * 60;
    let wanted_call = q.call.as_deref().map(normalise_call);
    let in_window: Vec<&Sighting> = store
        .sightings()
        .filter(|s| s.unix >= since && s.unix <= now + 120)
        .filter(|s| wanted_call.as_deref().is_none_or(|c| c == s.call))
        .filter(|s| q.bands.is_empty() || q.bands.iter().any(|b| b.eq_ignore_ascii_case(&s.band)))
        .filter(|s| q.sources.is_empty() || q.sources.contains(&s.source))
        .collect();

    // Rows with a known mode first; then the unknown-mode spots find a home.
    type Key = (String, String, Option<String>);
    let mut groups: BTreeMap<Key, Vec<&Sighting>> = BTreeMap::new();
    let mut unknown: Vec<&Sighting> = Vec::new();
    for s in &in_window {
        match &s.mode {
            Some(m) => groups
                .entry((s.call.clone(), s.band.clone(), Some(m.clone())))
                .or_default()
                .push(s),
            None => unknown.push(s),
        }
    }
    for s in unknown {
        let home = groups
            .iter()
            .filter(|((call, band, _), _)| *call == s.call && *band == s.band)
            .filter_map(|(k, v)| {
                let f = v.iter().max_by_key(|x| x.unix).and_then(|x| x.freq_khz)?;
                let d = (f - s.freq_khz?).abs();
                (d <= SAME_SIGNAL_KHZ).then(|| (k.clone(), d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, _)| k);
        let key = home.unwrap_or_else(|| (s.call.clone(), s.band.clone(), None));
        groups.entry(key).or_default().push(s);
    }

    let mut rows: Vec<ActivityRow> = groups
        .into_iter()
        .filter(|((_, _, mode), _)| mode_matches(mode.as_deref(), &q.modes))
        .map(|((call, band, mode), mut v)| {
            v.sort_by_key(|s| s.unix);
            let latest = v[v.len() - 1];
            let first = v[0];
            let mut hearers: HashSet<&str> = HashSet::new();
            let mut by_continent: BTreeMap<String, (u32, HashSet<&str>, Option<i32>)> =
                BTreeMap::new();
            let mut sources: Vec<SightingSource> = vec![];
            let mut reported_as: Vec<String> = vec![];
            let mut nearest: Option<NearestHearer> = None;
            let (mut best, mut here_best) = (None::<i32>, None::<i32>);
            let mut heard_here = false;
            for s in &v {
                if !sources.contains(&s.source) {
                    sources.push(s.source);
                }
                if s.reported_as != call && !reported_as.contains(&s.reported_as) {
                    reported_as.push(s.reported_as.clone());
                }
                if let Some(h) = &s.heard_by {
                    hearers.insert(h);
                }
                best = match (best, s.snr) {
                    (Some(a), Some(b)) => Some(a.max(b)),
                    (a, b) => a.or(b),
                };
                if s.source == SightingSource::Local {
                    heard_here = true;
                    here_best = match (here_best, s.snr) {
                        (Some(a), Some(b)) => Some(a.max(b)),
                        (a, b) => a.or(b),
                    };
                }
                if let Some(c) = &s.continent {
                    let e = by_continent.entry(c.clone()).or_default();
                    e.0 += 1;
                    if let Some(h) = &s.heard_by {
                        e.1.insert(h);
                    }
                    e.2 = match (e.2, s.snr) {
                        (Some(a), Some(b)) => Some(a.max(b)),
                        (a, b) => a.or(b),
                    };
                }
                if let (Some(home), Some(at), Some(by)) = (station, s.heard_at, &s.heard_by)
                    && s.source != SightingSource::Local
                {
                    let km = distance_km(home, at);
                    if nearest.as_ref().is_none_or(|n| km < n.km) {
                        nearest = Some(NearestHearer {
                            call: by.clone(),
                            km: km.round(),
                            snr: s.snr,
                            time: iso_utc(s.unix),
                            source: s.source,
                        });
                    }
                }
            }
            sources.sort();
            let mut continents: Vec<ContinentReports> = by_continent
                .into_iter()
                .map(|(continent, (reports, st, best_snr))| ContinentReports {
                    continent,
                    reports,
                    stations: st.len() as u32,
                    best_snr,
                })
                .collect();
            continents.sort_by(|a, b| {
                b.reports
                    .cmp(&a.reports)
                    .then(a.continent.cmp(&b.continent))
            });
            let freq_khz = v.iter().rev().find_map(|s| s.freq_khz);
            ActivityRow {
                reported_as,
                band,
                mode,
                freq_khz: freq_khz.map(|f| (f * 10.0).round() / 10.0),
                first_heard: iso_utc(first.unix),
                last_heard: iso_utc(latest.unix),
                age_minutes: ((now - latest.unix).max(0) / 60) as u32,
                reports: v.len() as u32,
                hearers: hearers.len() as u32,
                sources,
                heard_here,
                best_snr: best,
                here_snr: here_best,
                continents,
                nearest,
                dx_grid: v.iter().rev().find_map(|s| s.dx_grid.clone()),
                comment: v.iter().rev().find_map(|s| s.comment.clone()),
                forecast: None,
                call,
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.last_heard
            .cmp(&a.last_heard)
            .then_with(|| a.call.cmp(&b.call))
            .then_with(|| a.band.cmp(&b.band))
    });
    rows
}

/// What the server tells clients about the module.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct DxpedSettings {
    /// Collect reports at all. With this off nothing is fetched or followed.
    pub enabled: bool,
    /// Read NG3K's announcements.
    pub ng3k: bool,
    /// Read Club Log's expedition list and Live Streams.
    pub clublog: bool,
    /// Follow the followed calls on PSK Reporter's live feed.
    pub pskreporter: bool,
    /// Follow the Reverse Beacon Network's CW/RTTY and FT8 skimmer feeds.
    pub rbn: bool,
}

impl DxpedSettings {
    /// Everything on: what a new server starts with once the module is switched on.
    pub fn all_on() -> Self {
        Self {
            enabled: true,
            ng3k: true,
            clublog: true,
            pskreporter: true,
            rbn: true,
        }
    }
}

/// How each source is doing.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct SourceStatus {
    /// `ng3k`, `clublog`, `livestreams`, `pskreporter`, `rbn_cw`, `rbn_ft8`, `cluster`, `wsjtx`.
    pub source: String,
    /// `off`, `waiting`, `ok`, `connecting`, `connected`, `retrying`, `error`.
    pub state: String,
    pub message: Option<String>,
    /// When last fetched, or when the last report came (ISO 8601 UTC).
    pub last: Option<String>,
    /// Reports of followed calls in the last hour.
    pub reports_last_hour: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct DxpedStatus {
    pub settings: DxpedSettings,
    pub sources: Vec<SourceStatus>,
    /// Calls being followed now.
    pub followed: Vec<String>,
    pub credit: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unix(text: &str) -> i64 {
        parse_utc(text).unwrap()
    }

    #[test]
    fn date_ranges() {
        let r = |t: &str| parse_date_range(t).map(|(a, b)| format!("{a}/{b}"));
        assert_eq!(
            r("Oct 25-Dec 20, 2026").as_deref(),
            Some("2026-10-25/2026-12-20")
        );
        assert_eq!(
            r("Dec 10-16, 2026").as_deref(),
            Some("2026-12-10/2026-12-16")
        );
        assert_eq!(
            r("Nov 26, 2026-Jan 6, 2027").as_deref(),
            Some("2026-11-26/2027-01-06")
        );
        assert_eq!(
            r("Dec 28-Jan 5, 2027").as_deref(),
            Some("2026-12-28/2027-01-05")
        );
        assert_eq!(r("Dec 12, 2026").as_deref(), Some("2026-12-12/2026-12-12"));
        assert_eq!(
            r("Dec 12 \u{2013} 20, 2026").as_deref(),
            Some("2026-12-12/2026-12-20")
        );
        assert_eq!(r("sometime soon"), None);
        assert_eq!(r("Dec 40-41, 2026"), None);
    }

    #[test]
    fn utc_times() {
        assert_eq!(parse_utc("1970-01-02 00:00:00"), Some(86_400));
        assert_eq!(parse_utc("1970-01-02 00:01"), Some(86_460));
        assert_eq!(parse_utc("1970-01-02T00:00:01Z"), Some(86_401));
        assert_eq!(parse_utc("1970-01-02"), Some(86_400));
        assert_eq!(parse_utc("nonsense"), None);
        assert_eq!(iso_utc(unix("2026-12-12 09:30:00")), "2026-12-12T09:30:00Z");
    }

    const RSS: &str = r#"<?xml version="1.0"?><rss version="2.0"><channel>
<title>NG3K ADXO</title>
<item>
<title>Madagascar: Oct 25-Dec 20, 2026 -- 5R8IC -- QSL via: LoTW</title>
<description>Oct 25-Dec 20, 2026 --&lt;br&gt;Madagascar --&lt;br&gt;5R8IC --&lt;br&gt;QSL: LoTW --&lt;br&gt;Source: TDDX (Oct 30, 2026) --&lt;br&gt;By F6ICX fm Ste Marie I (IOTA AF-090); HF; mainly CW</description>
<link>https://www.qrz.com/db/5R8IC</link>
</item>
<item>
<title>Falkland Is: Dec 12, 2026-Jan 2, 2027 -- VP8THW -- QSL via: M0URX</title>
<description><![CDATA[Dec 12, 2026-Jan 2, 2027 --
Falkland Is --
VP8THW --
QSL: M0URX --
Source: DXW.Net (Dec 1, 2026) --
By G3XYZ; 40-10m; CW SSB FT8 &amp; FT4]]></description>
<link>https://www.ng3k.com/Misc/adxo.html</link>
</item>
<item><title>broken item</title></item>
<item>
<title>Uganda: Nov 8-Dec 29, 2026 -- 5X7W, 5X1Q -- QSL via: LoTW</title>
<description>By SM0HPL</description>
<link>x</link>
</item>
</channel></rss>"#;

    #[test]
    fn reads_ng3k() {
        let a = parse_ng3k_rss(RSS);
        assert_eq!(a.len(), 4);
        assert_eq!(a[0].call, "5R8IC");
        assert_eq!(a[0].entity.as_deref(), Some("Madagascar"));
        assert_eq!(a[0].start.as_deref(), Some("2026-10-25"));
        assert_eq!(a[0].end.as_deref(), Some("2026-12-20"));
        assert_eq!(a[0].qsl.as_deref(), Some("LoTW"));
        assert_eq!(a[0].reported_by.as_deref(), Some("TDDX (Oct 30, 2026)"));
        assert_eq!(
            a[0].info.as_deref(),
            Some("By F6ICX fm Ste Marie I (IOTA AF-090); HF; mainly CW")
        );
        assert_eq!(a[1].call, "VP8THW");
        assert_eq!(a[1].end.as_deref(), Some("2027-01-02"));
        assert_eq!(
            a[1].info.as_deref(),
            Some("By G3XYZ; 40-10m; CW SSB FT8 & FT4")
        );
        assert_eq!(a[2].call, "5X7W");
        assert_eq!(a[3].call, "5X1Q");
        assert_eq!(a[3].info.as_deref(), Some("By SM0HPL"));
    }

    #[test]
    fn reads_clublog() {
        let e = parse_clublog_expeditions(
            r#"[["3G0YM","2026-12-09 01:53:00","6827"],["VP8\/G4ABC","2026-12-08 01:55:00",12],["bad"]]"#,
        )
        .unwrap();
        assert_eq!(e.len(), 2);
        assert_eq!(e[0].call, "3G0YM");
        assert_eq!(e[0].qsos, 6827);
        assert_eq!(e[1].call, "VP8/G4ABC");
        assert_eq!(e[1].qsos, 12);
        assert!(parse_clublog_expeditions("<html>").is_err());

        let l = parse_clublog_livestreams(
            r#"[["5X7W","286","2026-12-11 20:29","https:\/\/clublog.org\/livestream\/5X7W"]]"#,
        )
        .unwrap();
        assert_eq!(l[0].call, "5X7W");
        assert_eq!(l[0].url, "https://clublog.org/livestream/5X7W");
        assert_eq!(l[0].last, unix("2026-12-11 20:29"));
    }

    fn announced(call: &str, start: &str, end: &str) -> Announced {
        Announced {
            call: call.into(),
            entity: Some("Somewhere".into()),
            start: Some(start.into()),
            end: Some(end.into()),
            qsl: None,
            info: None,
            link: None,
            reported_by: None,
        }
    }

    #[test]
    fn directory() {
        let now = unix("2026-12-12 09:00:00");
        let a = vec![
            announced("5H1LM", "2026-12-06", "2026-12-15"),
            announced("C21GD", "2026-12-20", "2026-12-26"),
            announced("XU7O", "2026-11-01", "2026-12-11"), // ended yesterday: still in grace
            announced("OLD1", "2026-10-01", "2026-11-01"),
            announced("QUIET", "2026-12-01", "2026-12-31"),
        ];
        let c = vec![
            ClublogExpedition {
                call: "3G0YM".into(),
                last_qso: now - 3600,
                qsos: 6827,
            },
            ClublogExpedition {
                call: "LONGAGO".into(),
                last_qso: now - 30 * 86_400,
                qsos: 5,
            },
            ClublogExpedition {
                call: "C21GD".into(), // early arrival, before the announced start
                last_qso: now - 600,
                qsos: 30,
            },
        ];
        let m = vec![
            ManualEntry {
                call: "zl9abc".into(),
                entity: None,
                start: None,
                end: None,
                note: Some("Heard about it on the club net".into()),
                hidden: false,
            },
            ManualEntry {
                call: "QUIET".into(),
                entity: None,
                start: None,
                end: None,
                note: None,
                hidden: true,
            },
        ];
        let d = build_directory(&a, &c, &[], &m, now);
        let state = |call: &str| {
            d.iter()
                .find(|x| x.call == call)
                .map(|x| (x.state, x.followed))
        };
        assert_eq!(state("5H1LM"), Some((DxpedState::OnNow, true)));
        assert_eq!(state("XU7O"), Some((DxpedState::OnNow, true)));
        assert_eq!(state("3G0YM"), Some((DxpedState::OnNow, true)));
        assert_eq!(state("ZL9ABC"), Some((DxpedState::OnNow, true)));
        // Club Log says it's on, but the announcement starts later: shown as upcoming, not followed.
        assert_eq!(state("C21GD"), Some((DxpedState::Upcoming, false)));
        assert_eq!(state("QUIET"), Some((DxpedState::OnNow, false)));
        assert_eq!(state("OLD1"), None);
        assert_eq!(state("LONGAGO"), None);
        assert_eq!(d[0].state, DxpedState::OnNow);
        assert_eq!(d.last().unwrap().call, "C21GD");
        let g = d.iter().find(|x| x.call == "3G0YM").unwrap();
        assert_eq!(g.clublog_qsos, Some(6827));
        assert_eq!(g.sources, vec!["clublog".to_string()]);
    }

    #[test]
    fn matching_calls() {
        let followed: HashSet<String> = ["VP8TAA".to_string(), "3B9/M0CFW".to_string()].into();
        assert_eq!(
            followed_call("vp8taa", &followed).map(String::as_str),
            Some("VP8TAA")
        );
        assert_eq!(
            followed_call("VP8TAA/P", &followed).map(String::as_str),
            Some("VP8TAA")
        );
        assert_eq!(
            followed_call("VP8TAA-#", &followed).map(String::as_str),
            Some("VP8TAA")
        );
        assert_eq!(
            followed_call("3B9/M0CFW", &followed).map(String::as_str),
            Some("3B9/M0CFW")
        );
        assert_eq!(followed_call("VP8TAB", &followed), None);
        assert_eq!(followed_call("VP8TAA/VP9", &followed), None);
    }

    #[test]
    fn modes() {
        assert_eq!(mode_key("usb").as_deref(), Some("SSB"));
        assert_eq!(mode_key("~").as_deref(), Some("FT8"));
        assert_eq!(mode_key("+").as_deref(), Some("FT4"));
        assert_eq!(mode_key("").as_deref(), None);
        assert_eq!(forecast_mode(Some("FT4")), Mode::Ft8);
        assert_eq!(forecast_mode(Some("CW")), Mode::Cw);
        assert_eq!(forecast_mode(None), Mode::Ssb);
    }

    #[allow(clippy::too_many_arguments)]
    fn sighting(
        source: SightingSource,
        band: &str,
        mode: Option<&str>,
        khz: f64,
        unix: i64,
        by: &str,
        at: (f64, f64),
        cont: &str,
        snr: Option<i32>,
    ) -> Sighting {
        Sighting {
            call: "VP8TAA".into(),
            reported_as: "VP8TAA".into(),
            band: band.into(),
            mode: mode.map(str::to_owned),
            freq_khz: Some(khz),
            unix,
            source,
            heard_by: Some(by.into()),
            heard_at: Some(at),
            continent: Some(cont.into()),
            snr,
            dx_grid: None,
            comment: None,
        }
    }

    #[test]
    fn rows_from_sightings() {
        let now = unix("2026-12-12 09:00:00");
        let mut store = ActivityStore::default();
        use SightingSource::*;
        // FT8 Fox on 20 m, heard in Europe and Oceania, and here.
        store.add(sighting(
            Pskreporter,
            "20m",
            Some("FT8"),
            14_090.4,
            now - 300,
            "G4ABC",
            (52.0, -1.0),
            "EU",
            Some(-12),
        ));
        store.add(sighting(
            Pskreporter,
            "20m",
            Some("FT8"),
            14_090.4,
            now - 200,
            "DL1XX",
            (50.0, 8.0),
            "EU",
            Some(-5),
        ));
        store.add(sighting(
            Pskreporter,
            "20m",
            Some("FT8"),
            14_090.4,
            now - 100,
            "VK3ABC",
            (-37.8, 145.0),
            "OC",
            Some(-18),
        ));
        store.add(Sighting {
            source: Local,
            heard_by: None,
            heard_at: None,
            continent: None,
            snr: Some(-15),
            ..sighting(
                Local,
                "20m",
                Some("FT8"),
                14_090.4,
                now - 60,
                "",
                (0.0, 0.0),
                "",
                None,
            )
        });
        // A cluster spot with no mode near the Fox's frequency joins its row.
        let mut spot = sighting(
            Cluster,
            "20m",
            None,
            14_091.0,
            now - 30,
            "W1AW",
            (41.7, -72.7),
            "NA",
            None,
        );
        spot.comment = Some("F/H".into());
        store.add(spot);
        // CW on 40 m from a skimmer, 50 minutes ago.
        store.add(sighting(
            Rbn,
            "40m",
            Some("CW"),
            7_023.0,
            now - 3000,
            "ZL2HAM",
            (-41.3, 174.8),
            "OC",
            Some(14),
        ));
        // Two hours ago: outside a 1-hour window.
        store.add(sighting(
            Cluster,
            "17m",
            Some("SSB"),
            18_130.0,
            now - 7200,
            "JA1ABC",
            (35.0, 139.0),
            "AS",
            None,
        ));

        let nelson = Some((-41.27, 173.28));
        let q = ActivityQuery {
            minutes: 60,
            ..Default::default()
        };
        let rows = summarise(&store, &q, nelson, now);
        assert_eq!(rows.len(), 2);
        let ft8 = &rows[0];
        assert_eq!(
            (ft8.band.as_str(), ft8.mode.as_deref()),
            ("20m", Some("FT8"))
        );
        assert_eq!(ft8.reports, 5);
        assert_eq!(ft8.freq_khz, Some(14_091.0));
        assert!(ft8.heard_here);
        assert_eq!(ft8.here_snr, Some(-15));
        assert_eq!(ft8.best_snr, Some(-5));
        assert_eq!(ft8.continents[0].continent, "EU");
        assert_eq!(ft8.continents[0].stations, 2);
        assert_eq!(ft8.nearest.as_ref().unwrap().call, "VK3ABC");
        assert_eq!(ft8.comment.as_deref(), Some("F/H"));
        assert_eq!(ft8.age_minutes, 0);
        assert_eq!(ft8.sources, vec![Local, Cluster, Pskreporter]);
        let cw = &rows[1];
        assert_eq!(cw.mode.as_deref(), Some("CW"));
        assert_eq!(cw.age_minutes, 50);

        // A 15-minute window drops the 40 m CW.
        let q15 = ActivityQuery {
            minutes: 15,
            ..Default::default()
        };
        assert_eq!(summarise(&store, &q15, nelson, now).len(), 1);
        // Mode groups and bands.
        let digital = ActivityQuery {
            minutes: 180,
            modes: vec!["digital".into()],
            ..Default::default()
        };
        assert_eq!(summarise(&store, &digital, nelson, now).len(), 1);
        let phone = ActivityQuery {
            minutes: 180,
            modes: vec!["phone".into()],
            ..Default::default()
        };
        assert_eq!(summarise(&store, &phone, nelson, now)[0].band, "17m");
        let forty = ActivityQuery {
            minutes: 180,
            bands: vec!["40M".into()],
            ..Default::default()
        };
        assert_eq!(summarise(&store, &forty, nelson, now).len(), 1);
        let skimmers = ActivityQuery {
            minutes: 180,
            sources: vec![Rbn],
            ..Default::default()
        };
        assert_eq!(summarise(&store, &skimmers, nelson, now)[0].band, "40m");

        // Pruning keeps three hours, and only followed calls.
        store.add(sighting(
            Cluster,
            "17m",
            Some("SSB"),
            18_130.0,
            now - 4 * 3600,
            "JA1ABC",
            (35.0, 139.0),
            "AS",
            None,
        ));
        let followed: HashSet<String> = ["VP8TAA".to_string()].into();
        store.prune(now, &followed);
        assert_eq!(store.len(), 7);
        store.prune(now, &HashSet::new());
        assert!(store.is_empty());
    }
}
