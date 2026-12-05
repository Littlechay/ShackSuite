//! Live propagation: who is hearing whom, on which band, how well and how recently.
//!
//! Reports come from cluster spots (spotter hears spotted station), WSJT-X decodes (this
//! station hears the sender; two other stations in QSO hear each other), and PSK Reporter
//! (this station's own reports, and the worldwide feed for chosen bands). [`PathStore`] keeps
//! them grouped by band and the four-character squares at each end, with the last few signal
//! reports, so a busy worldwide feed stays a bounded size. Nothing here touches the network.
//!
//! [`season_paths`] does the same from the log: QSOs made at about this time of day and this
//! time of year, in any year.

use std::collections::{HashMap, VecDeque};

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::history::Mark;

/// Where a report came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PathSource {
    /// A DX cluster spot: the spotter (often a skimmer) heard the spotted station.
    Cluster,
    /// WSJT-X: this station decoded the sender, or two others were heard in QSO.
    Wsjtx,
    /// PSK Reporter: reports of this station, or the worldwide feed.
    Pskreporter,
}

impl PathSource {
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "cluster" => Some(Self::Cluster),
            "wsjtx" => Some(Self::Wsjtx),
            "pskreporter" | "pskr" => Some(Self::Pskreporter),
            _ => None,
        }
    }
}

/// The server-side choices for the propagation layer: whether to follow PSK Reporter's
/// worldwide feed, and for which bands. Everything else is chosen on the map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct PropSettings {
    pub global: bool,
    /// Lower-case bands (`20m`). At most [`PropSettings::MAX_BANDS`].
    pub global_bands: Vec<String>,
}

impl PropSettings {
    pub const MAX_BANDS: usize = 12;

    /// Bands lower-cased, known ones only, without repeats.
    pub fn validated(mut self) -> Self {
        let mut bands: Vec<String> = Vec::new();
        for b in &self.global_bands {
            let b = b.trim().to_ascii_lowercase();
            if GLOBAL_BANDS.contains(&b.as_str()) && !bands.contains(&b) {
                bands.push(b);
            }
        }
        bands.truncate(Self::MAX_BANDS);
        self.global_bands = bands;
        self
    }
}

/// Bands that can be followed worldwide, as PSK Reporter names them in its topics.
pub const GLOBAL_BANDS: &[&str] = &[
    "160m", "80m", "60m", "40m", "30m", "20m", "17m", "15m", "12m", "10m", "6m", "2m",
];

/// How the worldwide feed is doing.
#[derive(Debug, Clone, Default, PartialEq, Serialize, ToSchema)]
pub struct GlobalFeedStatus {
    /// `off`, `connecting`, `connected` or `retrying`.
    pub state: String,
    pub message: Option<String>,
    /// Reports received in the last minute.
    pub per_minute: u32,
}

/// One end of a path.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct PathEnd {
    pub call: String,
    pub lat: f64,
    /// Degrees east.
    pub lon: f64,
}

/// One report: `rx` heard `tx` on `band`, at `unix` seconds.
#[derive(Debug, Clone, PartialEq)]
pub struct PathReport {
    pub band: String,
    pub mode: Option<String>,
    pub tx: PathEnd,
    pub rx: PathEnd,
    pub snr: Option<i32>,
    pub unix: i64,
    pub source: PathSource,
    /// The two stations were in QSO with each other (from a WSJT-X exchange).
    pub qso: bool,
}

/// A path as the map draws it: the best signal and newest report in the window asked for.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct PropPath {
    pub band: String,
    pub mode: Option<String>,
    pub source: PathSource,
    pub tx: PathEnd,
    pub rx: PathEnd,
    /// The best signal report in the window, dB (none from most cluster spots).
    pub snr: Option<i32>,
    /// Seconds since the newest report.
    pub age: i64,
    /// Reports in the window.
    pub count: u32,
    /// The two stations were in QSO with each other.
    pub qso: bool,
}

/// Which paths to give.
#[derive(Debug, Clone, Default)]
pub struct PathQuery {
    /// Lower-case bands; empty for all.
    pub bands: Vec<String>,
    /// How far back, in minutes.
    pub minutes: u32,
    /// Empty for all.
    pub sources: Vec<PathSource>,
    /// The most to give, newest first.
    pub limit: usize,
}

/// The four-character square of a place, used to group reports.
fn square(lat: f64, lon: f64) -> String {
    let lon = (lon + 180.0).clamp(0.0, 359.999);
    let lat = (lat + 90.0).clamp(0.0, 179.999);
    let f = |n: f64| char::from(b'A' + n as u8);
    format!(
        "{}{}{}{}",
        f(lon / 20.0),
        f(lat / 10.0),
        ((lon % 20.0) / 2.0) as u8,
        (lat % 10.0) as u8
    )
}

#[derive(Debug, Clone)]
struct Held {
    path: PathReport,
    /// The newest reports first: (unix, snr), at most [`SAMPLES`].
    samples: VecDeque<(i64, Option<i32>)>,
}

const SAMPLES: usize = 8;

/// Reports grouped by band, source and the squares at each end.
#[derive(Debug, Default)]
pub struct PathStore {
    held: HashMap<(String, PathSource, String, String), Held>,
}

impl PathStore {
    /// Most groups kept; the oldest go first beyond this.
    pub const MAX: usize = 150_000;
    /// How long a group is kept after its last report: the longest window offered.
    pub const KEEP_SECONDS: i64 = 3 * 3600;

    pub fn len(&self) -> usize {
        self.held.len()
    }

    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }

    pub fn add(&mut self, report: PathReport) {
        let key = (
            report.band.to_ascii_lowercase(),
            report.source,
            square(report.tx.lat, report.tx.lon),
            square(report.rx.lat, report.rx.lon),
        );
        let sample = (report.unix, report.snr);
        match self.held.get_mut(&key) {
            Some(h) => {
                if report.unix >= h.path.unix {
                    let qso = h.path.qso || report.qso;
                    h.path = report;
                    h.path.qso = qso;
                }
                h.samples.push_front(sample);
                h.samples
                    .make_contiguous()
                    .sort_by_key(|s| std::cmp::Reverse(s.0));
                h.samples.truncate(SAMPLES);
            }
            None => {
                self.held.insert(
                    key,
                    Held {
                        path: report,
                        samples: VecDeque::from([sample]),
                    },
                );
            }
        }
    }

    /// Drops groups with nothing newer than [`KEEP_SECONDS`], then the oldest beyond [`MAX`].
    pub fn prune(&mut self, now: i64) {
        self.held
            .retain(|_, h| now - h.path.unix <= Self::KEEP_SECONDS);
        if self.held.len() > Self::MAX {
            let mut times: Vec<i64> = self.held.values().map(|h| h.path.unix).collect();
            let cut = times.len() - Self::MAX;
            let (_, nth, _) = times.select_nth_unstable(cut);
            let oldest_kept = *nth;
            self.held.retain(|_, h| h.path.unix >= oldest_kept);
        }
    }

    /// The paths heard in the window, newest first.
    pub fn paths(&self, q: &PathQuery, now: i64) -> Vec<PropPath> {
        let since = now - i64::from(q.minutes.max(1)) * 60;
        let mut out: Vec<PropPath> = self
            .held
            .iter()
            .filter(|((band, source, _, _), h)| {
                h.path.unix >= since
                    && (q.bands.is_empty() || q.bands.iter().any(|b| b.eq_ignore_ascii_case(band)))
                    && (q.sources.is_empty() || q.sources.contains(source))
            })
            .map(|(_, h)| {
                let recent = h.samples.iter().filter(|(t, _)| *t >= since);
                let (count, snr) = recent.fold((0u32, None::<i32>), |(n, best), (_, s)| {
                    (
                        n + 1,
                        match (best, s) {
                            (Some(b), Some(s)) => Some(b.max(*s)),
                            (b, s) => b.or(*s),
                        },
                    )
                });
                PropPath {
                    band: h.path.band.to_ascii_lowercase(),
                    mode: h.path.mode.clone(),
                    source: h.path.source,
                    tx: h.path.tx.clone(),
                    rx: h.path.rx.clone(),
                    snr,
                    age: (now - h.path.unix).max(0),
                    count,
                    qso: h.path.qso,
                }
            })
            .collect();
        out.sort_by_key(|p| p.age);
        out.truncate(q.limit.max(1));
        out
    }
}

/// A signal report in a cluster spot's comment, as skimmers give it (`CW 12 dB 25 WPM`,
/// `FT8 -15 dB`).
pub fn snr_in_comment(comment: &str) -> Option<i32> {
    let words: Vec<&str> = comment.split_whitespace().collect();
    words
        .windows(2)
        .find_map(|w| {
            if w[1].eq_ignore_ascii_case("dB") {
                w[0].trim_start_matches('+')
                    .parse::<i32>()
                    .ok()
                    .filter(|n| (-40..=80).contains(n))
            } else {
                None
            }
        })
        .or_else(|| {
            words.iter().find_map(|w| {
                let n = w.strip_suffix("dB").or_else(|| w.strip_suffix("DB"))?;
                n.trim_start_matches('+')
                    .parse::<i32>()
                    .ok()
                    .filter(|n| (-40..=80).contains(n))
            })
        })
}

/// Where the log has reached at about this time of day and year: one point per band and
/// square, with how many QSOs and the latest date.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct SeasonPoint {
    pub band: String,
    pub lat: f64,
    pub lon: f64,
    pub qsos: u32,
    /// The most recent QSO counted (`YYYY-MM-DD`).
    pub last: String,
    /// Distinct years with a QSO here.
    pub years: u32,
}

/// Days since the start of the year (0-based), from `YYYY-MM-DD`.
fn day_of_year(date: &str) -> Option<i32> {
    let mut parts = date.get(..10)?.split('-');
    let (y, m, d): (i32, i32, i32) = (
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    );
    const BEFORE: [i32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let extra = i32::from(leap && m > 2);
    Some(BEFORE.get(usize::try_from(m - 1).ok()?)? + d - 1 + extra)
}

fn minutes_of_day(time: &str) -> Option<i32> {
    let h: i32 = time.get(..2)?.parse().ok()?;
    let m: i32 = time.get(3..5)?.parse().ok()?;
    Some(h * 60 + m)
}

/// Circular distance between two values on a cycle of `size`.
fn apart(a: i32, b: i32, size: i32) -> i32 {
    let d = (a - b).rem_euclid(size);
    d.min(size - d)
}

/// QSOs within `minutes` of the time of day of `now_time` (`HH:MM`) and within `days` of
/// the day of year of `now_date`, in any year, grouped by band and square.
pub fn season_paths(
    marks: &[Mark],
    now_date: &str,
    now_time: &str,
    minutes: i32,
    days: i32,
    bands: &[String],
) -> Vec<SeasonPoint> {
    let (Some(today), Some(now)) = (day_of_year(now_date), minutes_of_day(now_time)) else {
        return Vec::new();
    };
    let mut groups: HashMap<(String, String), (SeasonPoint, Vec<String>)> = HashMap::new();
    for m in marks {
        let (Some(band), Some((lat, lon))) = (m.band.as_deref(), m.lat_lon) else {
            continue;
        };
        if !bands.is_empty() && !bands.iter().any(|b| b.eq_ignore_ascii_case(band)) {
            continue;
        }
        let (Some(day), Some(time)) = (day_of_year(&m.date), minutes_of_day(&m.time)) else {
            continue;
        };
        if apart(day, today, 365) > days || apart(time, now, 1440) > minutes {
            continue;
        }
        let key = (band.to_owned(), square(lat, lon));
        let year = m.date.get(..4).unwrap_or("").to_owned();
        let entry = groups.entry(key).or_insert_with(|| {
            (
                SeasonPoint {
                    band: band.to_owned(),
                    lat,
                    lon,
                    qsos: 0,
                    last: String::new(),
                    years: 0,
                },
                Vec::new(),
            )
        });
        entry.0.qsos += 1;
        if m.date > entry.0.last {
            entry.0.last = m.date.clone();
        }
        if !entry.1.contains(&year) {
            entry.1.push(year);
        }
    }
    let mut out: Vec<SeasonPoint> = groups
        .into_values()
        .map(|(mut p, years)| {
            p.years = years.len() as u32;
            p
        })
        .collect();
    out.sort_by(|a, b| b.qsos.cmp(&a.qsos).then_with(|| a.band.cmp(&b.band)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn end(call: &str, lat: f64, lon: f64) -> PathEnd {
        PathEnd {
            call: call.into(),
            lat,
            lon,
        }
    }

    fn report(band: &str, tx: (f64, f64), snr: Option<i32>, unix: i64) -> PathReport {
        PathReport {
            band: band.into(),
            mode: Some("FT8".into()),
            tx: end("JA1XYZ", tx.0, tx.1),
            rx: end("ZL1OSC", -41.3, 173.3),
            snr,
            unix,
            source: PathSource::Pskreporter,
            qso: false,
        }
    }

    #[test]
    fn reports_are_grouped_by_band_and_squares() {
        let mut store = PathStore::default();
        store.add(report("20m", (35.6, 139.7), Some(-12), 1000));
        store.add(report("20m", (35.65, 139.72), Some(-3), 1500)); // the same square
        store.add(report("20m", (35.6, 139.7), Some(-20), 1600));
        store.add(report("40m", (35.6, 139.7), None, 1700));
        assert_eq!(store.len(), 2);

        let q = PathQuery {
            bands: vec!["20m".into()],
            minutes: 60,
            sources: vec![],
            limit: 100,
        };
        let paths = store.paths(&q, 1800);
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0].snr, Some(-3));
        assert_eq!(paths[0].count, 3);
        assert_eq!(paths[0].age, 200);

        // A short window counts only the newer reports.
        let recent = store.paths(
            &PathQuery {
                minutes: 5,
                ..q.clone()
            },
            1800,
        );
        assert_eq!(recent[0].snr, Some(-3));
        assert_eq!(recent[0].count, 2);
        let narrow = store.paths(
            &PathQuery {
                minutes: 4,
                ..q.clone()
            },
            1800,
        );
        assert_eq!(narrow[0].snr, Some(-20));
        assert!(
            store
                .paths(
                    &PathQuery {
                        minutes: 1,
                        ..q.clone()
                    },
                    1800
                )
                .is_empty()
        );

        // All bands, newest first; and by source.
        let all = store.paths(
            &PathQuery {
                bands: vec![],
                ..q.clone()
            },
            1800,
        );
        assert_eq!(
            all.iter().map(|p| p.band.as_str()).collect::<Vec<_>>(),
            ["40m", "20m"]
        );
        let cluster = PathQuery {
            sources: vec![PathSource::Cluster],
            ..q
        };
        assert!(store.paths(&cluster, 1800).is_empty());

        store.prune(1700 + PathStore::KEEP_SECONDS + 1);
        assert!(store.is_empty());
    }

    #[test]
    fn signal_reports_in_spot_comments() {
        assert_eq!(snr_in_comment("CW 12 dB 25 WPM CQ"), Some(12));
        assert_eq!(snr_in_comment("FT8 -15 dB 1234 Hz"), Some(-15));
        assert_eq!(snr_in_comment("RTTY +8dB 45 BPS"), Some(8));
        assert_eq!(snr_in_comment("up 2 tnx QSO"), None);
        assert_eq!(snr_in_comment("599 dB"), None);
    }

    fn mark(band: &str, date: &str, time: &str, lat: f64) -> Mark {
        Mark {
            call: "W1AW".into(),
            date: date.into(),
            time: time.into(),
            band: Some(band.into()),
            mode: "FT8".into(),
            lat_lon: Some((lat, -72.0)),
            ..Default::default()
        }
    }

    #[test]
    fn the_log_at_this_time_of_day_and_year() {
        let marks = vec![
            mark("20m", "2024-12-01", "23:30:00", 41.5),
            mark("20m", "2025-12-20", "00:20:00", 41.6), // across midnight, same square
            mark("20m", "2025-06-01", "23:30:00", 41.5), // wrong season
            mark("20m", "2025-12-05", "12:00:00", 41.5), // wrong time
            mark("40m", "2025-12-29", "23:00:00", 30.0),
            mark("40m", "2025-01-10", "23:45:00", 30.0), // 36 days away, across new year
        ];
        let points = season_paths(&marks, "2026-12-05", "23:50", 60, 30, &[]);
        assert_eq!(points.len(), 2);
        let p20 = points.iter().find(|p| p.band == "20m").unwrap();
        assert_eq!(
            (p20.qsos, p20.years, p20.last.as_str()),
            (2, 2, "2025-12-20")
        );
        let p40 = points.iter().find(|p| p.band == "40m").unwrap();
        assert_eq!(
            p40.qsos, 1,
            "29 December is 24 days from 5 December; 10 January is 36"
        );
        let only40 = season_paths(&marks, "2026-12-05", "23:50", 60, 30, &["40m".into()]);
        assert_eq!(only40.len(), 1);
        assert!(season_paths(&marks, "bad", "23:50", 60, 30, &[]).is_empty());
    }
}
