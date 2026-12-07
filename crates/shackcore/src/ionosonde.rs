//! The latest readings of the world's ionosondes: the stations that sound the ionosphere
//! overhead every few minutes and give its critical frequency (foF2) and the MUF for a
//! 3000 km hop. The readings are gathered by the Lowell GIRO network from the stations'
//! operators; KC2G's propagation site publishes the latest from each station as JSON
//! (`/api/stations.json`), which the server fetches. This module reads it.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;

use crate::ionosphere::Measurement;

/// One station's latest reading.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Ionosonde {
    /// The URSI station code (`AU930`) and name (`Austin, TX, USA`).
    pub code: String,
    pub name: String,
    pub lat: f64,
    /// Degrees east, −180 to 180.
    pub lon: f64,
    /// When it was measured (UTC, ISO 8601).
    pub time: String,
    /// foF2 (MHz).
    pub fof2: Option<f64>,
    /// MUF for a 3000 km hop (MHz).
    pub muf3000: Option<f64>,
    /// The automatic scaling's confidence (0 to 100), if given.
    pub confidence: Option<f64>,
    /// Who supplied it (`giro`, `noaa`, `ingv`).
    pub source: Option<String>,
}

/// The readings as last fetched.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct IonosondeSet {
    pub stations: Vec<Ionosonde>,
    /// When the server last fetched them (UTC), and why the last fetch failed, if it did.
    pub fetched_at: Option<String>,
    pub error: Option<String>,
}

/// Readings with a confidence below this are not trusted.
pub const MIN_CONFIDENCE: f64 = 50.0;
/// Readings older than this (seconds) are not used to correct the model.
pub const MAX_AGE_S: i64 = 90 * 60;

fn number(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
    .filter(|f: &f64| f.is_finite())
}

fn text(v: Option<&Value>) -> Option<String> {
    v.and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// Reads KC2G's `stations.json`. Stations without a position or time are left out.
pub fn parse_stations(json: &str) -> Result<Vec<Ionosonde>, String> {
    let list: Vec<Value> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let mut stations: Vec<Ionosonde> = list
        .iter()
        .filter_map(|e| {
            let station = e.get("station")?;
            let lat = number(station.get("latitude"))?;
            let lon = number(station.get("longitude"))?;
            if !(-90.0..=90.0).contains(&lat) {
                return None;
            }
            Some(Ionosonde {
                code: text(station.get("code"))?,
                name: text(station.get("name")).unwrap_or_default(),
                lat,
                lon: (lon + 180.0).rem_euclid(360.0) - 180.0,
                time: text(e.get("time"))?,
                fof2: number(e.get("fof2")).filter(|f| *f > 0.0),
                muf3000: number(e.get("mufd")).filter(|f| *f > 0.0),
                confidence: number(e.get("cs")).filter(|c| *c >= 0.0),
                source: text(e.get("source")),
            })
        })
        .collect();
    if stations.is_empty() && !list.is_empty() {
        return Err("no usable stations in the ionosonde file".into());
    }
    stations.sort_by(|a, b| a.code.cmp(&b.code));
    Ok(stations)
}

/// Unix seconds from an ISO 8601 time with or without a zone (taken as UTC).
pub fn unix_from_iso(time: &str) -> Option<i64> {
    let t = time.trim().trim_end_matches('Z');
    let (date, clock) = t.split_once(['T', ' '])?;
    let mut d = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let mut c = clock
        .split(':')
        .map(|p| p.split('.').next().and_then(|s| s.parse::<i64>().ok()));
    let (h, min) = (c.next()??, c.next()??);
    let s = c.next().flatten().unwrap_or(0);
    // Days from civil (Howard Hinnant).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + h * 3600 + min * 60 + s)
}

impl IonosondeSet {
    /// The trustworthy, recent readings, for correcting the model at `now` (Unix seconds).
    pub fn measurements(&self, now: i64) -> Vec<Measurement> {
        self.stations
            .iter()
            .filter(|s| s.confidence.is_none_or(|c| c >= MIN_CONFIDENCE))
            .filter_map(|s| {
                let unix = unix_from_iso(&s.time)?;
                ((now - unix).abs() <= MAX_AGE_S).then_some(Measurement {
                    lat: s.lat,
                    lon: s.lon,
                    unix,
                    fof2: s.fof2?,
                    muf3000: s.muf3000,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"[
        {"station": {"name": "Austin, TX, USA", "code": "AU930", "latitude": "30.4",
                     "id": "1", "longitude": "262.3"},
         "time": "2026-12-07T01:10:05", "fof2": 8.6, "mufd": 28.827, "md": "3.352",
         "cs": 100.0, "source": "giro", "foe": null},
        {"station": {"name": "Somewhere", "code": "XX000", "latitude": "-41.0",
                     "longitude": "173.0"},
         "time": "2026-12-07T01:00:00", "fof2": 5.1, "mufd": null, "cs": 30.0},
        {"station": {"name": "No position", "code": "NP000"}, "time": "2026-12-07T01:00:00"}
    ]"#;

    #[test]
    fn reads_stations_in_map_longitudes() {
        let s = parse_stations(SAMPLE).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].code, "AU930");
        assert!((s[0].lon - -97.7).abs() < 1e-9);
        assert_eq!(s[0].muf3000, Some(28.827));
        assert_eq!(s[1].muf3000, None);
        assert!(parse_stations("{}").is_err());
    }

    #[test]
    fn only_confident_recent_readings_correct_the_model() {
        let set = IonosondeSet {
            stations: parse_stations(SAMPLE).unwrap(),
            ..Default::default()
        };
        let now = unix_from_iso("2026-12-07T01:30:00Z").unwrap();
        let m = set.measurements(now);
        assert_eq!(m.len(), 1, "the low-confidence one is left out");
        assert_eq!(m[0].fof2, 8.6);
        assert!(set.measurements(now + 3 * 3600).is_empty(), "too old");
    }

    #[test]
    fn iso_times() {
        assert_eq!(unix_from_iso("1970-01-01T00:00:00"), Some(0));
        assert_eq!(unix_from_iso("2026-12-01T12:00:00Z"), Some(1_796_126_400));
        assert_eq!(unix_from_iso("2000-02-29 00:00:00.5"), Some(951_782_400));
        assert_eq!(unix_from_iso("nonsense"), None);
    }
}
