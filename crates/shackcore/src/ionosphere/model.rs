//! The state of the ionosphere at a time: the CCIR monthly-median maps for the date and
//! solar level, nudged towards what ionosondes are measuring now.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::{ccir::Maps, igrf, sun};

/// An ionosonde's latest reading, for correcting the model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Measurement {
    pub lat: f64,
    pub lon: f64,
    /// When it was measured (Unix seconds).
    pub unix: i64,
    /// foF2 (MHz).
    pub fof2: f64,
    /// MUF for a 3000 km hop (MHz), if the station gives it.
    pub muf3000: Option<f64>,
}

/// How far (km) one ionosonde's reading is felt: its weight falls to 1/e at this distance.
const REACH_KM: f64 = 1600.0;
/// How long (s) a reading is trusted for: its weight falls to 1/e after this long, so a
/// prediction a few hours ahead is the median maps again.
const FRESH_S: f64 = 3.0 * 3600.0;
/// How strongly the median maps hold their own against a single reading at the same place.
const PRIOR: f64 = 0.35;

/// The ionosphere at one place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    /// Critical frequency of the F2 layer (MHz).
    pub fof2: f64,
    /// M(3000)F2: MUF(3000)F2 / foF2.
    pub m3000: f64,
    /// Critical frequency of the E layer (MHz).
    pub foe: f64,
    /// Electron gyrofrequency at 300 km (MHz).
    pub gyro: f64,
    /// The sun's zenith angle (degrees).
    pub zenith: f64,
}

impl Point {
    /// The MUF for a 3000 km hop (MHz).
    pub fn muf3000(&self) -> f64 {
        self.fof2 * self.m3000
    }
}

/// A Unix time as year, month, day and decimal hour (UTC).
pub fn civil(unix: i64) -> (i64, u32, u32, f64) {
    let days = unix.div_euclid(86_400);
    let secs = unix.rem_euclid(86_400);
    // Howard Hinnant's days-to-civil.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day, secs as f64 / 3600.0)
}

/// The ionosphere at a moment.
#[derive(Clone)]
pub struct Model {
    maps: Maps,
    unix: i64,
    ut: f64,
    year: f64,
    r12: f64,
    sun: (f64, f64),
    /// For each ionosonde: where it is, the log ratio of measured to model foF2 and of
    /// M(3000), and how much its reading still counts.
    corrections: Vec<(f64, f64, f64, f64, f64)>,
}

impl Model {
    /// The monthly-median ionosphere at a Unix time, for a 12-month smoothed sunspot number.
    pub fn new(unix: i64, r12: f64) -> Self {
        let (year, month, day, ut) = civil(unix);
        Self {
            maps: Maps::new(month, day, r12),
            unix,
            ut,
            year: year as f64 + (f64::from(month) - 0.5) / 12.0,
            r12,
            sun: sun::subsolar(unix),
            corrections: Vec::new(),
        }
    }

    /// The same moment, corrected towards ionosonde readings. Readings far in time from the
    /// moment count for less, so this can be applied to a forecast hours ahead.
    pub fn corrected(mut self, readings: &[Measurement]) -> Self {
        self.corrections.clear();
        for r in readings {
            if !(0.5..=30.0).contains(&r.fof2) {
                continue;
            }
            let age = (self.unix - r.unix).abs() as f64;
            let weight = (-age / FRESH_S).exp();
            if weight < 0.05 {
                continue;
            }
            let model = self.median(r.lat, r.lon);
            if model.fof2 <= 0.5 {
                continue;
            }
            let f = (r.fof2 / model.fof2).ln().clamp(-1.0, 1.0);
            let m = r
                .muf3000
                .filter(|v| (1.0..=80.0).contains(v))
                .map(|muf| ((muf / r.fof2) / model.m3000).ln().clamp(-0.5, 0.5))
                .unwrap_or(0.0);
            self.corrections.push((r.lat, r.lon, f, m, weight));
        }
        self
    }

    /// How many ionosonde readings are correcting the model.
    pub fn corrections(&self) -> usize {
        self.corrections.len()
    }

    pub fn unix(&self) -> i64 {
        self.unix
    }

    pub fn r12(&self) -> f64 {
        self.r12
    }

    /// Where the sun is overhead (latitude, longitude, degrees).
    pub fn subsolar(&self) -> (f64, f64) {
        self.sun
    }

    /// The sun's zenith angle at a place (degrees).
    pub fn zenith(&self, lat: f64, lon: f64) -> f64 {
        sun::zenith(lat, lon, self.sun)
    }

    /// The monthly median at a place, without corrections.
    fn median(&self, lat: f64, lon: f64) -> Point {
        let field = igrf::field(lat, lon, 300.0, self.year);
        let modip = igrf::modip_from_dip(field.dip(), lat);
        let fof2 = self.maps.fof2(modip, lat, lon, self.ut).max(0.5);
        let m3000 = self.maps.m3000(modip, lat, lon, self.ut).clamp(2.0, 4.5);
        let zenith = self.zenith(lat, lon);
        Point {
            fof2,
            m3000,
            foe: foe_at(zenith, self.r12),
            gyro: field.gyro_mhz(),
            zenith,
        }
    }

    /// The ionosphere at a place (degrees, east positive).
    pub fn at(&self, lat: f64, lon: f64) -> Point {
        let mut p = self.median(lat, lon);
        if self.corrections.is_empty() {
            return p;
        }
        let (mut wf, mut wm, mut total) = (0.0, 0.0, PRIOR);
        for &(clat, clon, f, m, w) in &self.corrections {
            let km = super::distance_km((lat, lon), (clat, clon));
            let w = w * (-(km / REACH_KM).powi(2)).exp();
            wf += w * f;
            wm += w * m;
            total += w;
        }
        p.fof2 *= (wf / total).exp();
        p.m3000 = (p.m3000 * (wm / total).exp()).clamp(2.0, 4.5);
        p
    }
}

/// foE (MHz) from the sun's zenith angle, after ITU-R P.1239: 0.9 [(180 + 1.44 R12) cos χ]^¼
/// by day, and at night the fourth root of 0.004 (1 + 0.021 Φ)², Φ being the solar flux
/// that goes with R12 (about 0.48 MHz in a middling year).
pub(crate) fn foe_at(zenith: f64, r12: f64) -> f64 {
    let flux = 63.7 + 0.728 * r12 + 0.00089 * r12 * r12;
    let night = (0.004 * (1.0 + 0.021 * flux).powi(2)).powf(0.25);
    let c = zenith.to_radians().cos();
    if c <= 0.0 {
        return night;
    }
    (0.9 * ((180.0 + 1.44 * r12) * c).powf(0.25)).max(night)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEC_2026_NOON_UTC: i64 = 1_796_126_400; // 2026-12-01 12:00 UTC

    #[test]
    fn civil_dates() {
        assert_eq!(civil(0), (1970, 1, 1, 0.0));
        let (y, m, d, h) = civil(DEC_2026_NOON_UTC);
        assert_eq!((y, m, d), (2026, 12, 1));
        assert!((h - 12.0).abs() < 1e-9);
        let (y, m, d, _) = civil(951_782_400);
        assert_eq!((y, m, d), (2000, 2, 29));
    }

    #[test]
    fn fof2_is_plausible_by_day_and_night() {
        let model = Model::new(DEC_2026_NOON_UTC, 80.0);
        // Northern winter midday in Europe: the winter anomaly makes foF2 high.
        let day = model.at(50.0, 5.0);
        assert!((7.0..=14.0).contains(&day.fof2), "{day:?}");
        assert!((2.6..=3.8).contains(&day.m3000), "{day:?}");
        // The same place at midnight is far lower.
        let night = Model::new(DEC_2026_NOON_UTC + 12 * 3600, 80.0).at(50.0, 5.0);
        assert!(night.fof2 < day.fof2 * 0.6, "{night:?}");
        assert!((1.5..=6.0).contains(&night.fof2), "{night:?}");
        // More sunspots, more ionisation.
        assert!(Model::new(DEC_2026_NOON_UTC, 150.0).at(50.0, 5.0).fof2 > day.fof2 * 1.15);
    }

    #[test]
    fn the_equatorial_anomaly_has_crests() {
        // Mid-afternoon in South-East Asia: foF2 peaks either side of the magnetic equator.
        let model = Model::new(DEC_2026_NOON_UTC - 5 * 3600, 100.0); // 14:00 local at 105° E
        let lon = 105.0;
        let equator = model.at(8.0, lon).fof2; // near the dip equator here
        let crest_n = model.at(22.0, lon).fof2;
        let crest_s = model.at(-8.0, lon).fof2;
        assert!(crest_n > equator, "{crest_n} {equator}");
        assert!(crest_s > equator, "{crest_s} {equator}");
    }

    #[test]
    fn ionosondes_pull_the_model_near_them_only() {
        let model = Model::new(DEC_2026_NOON_UTC, 80.0);
        let here = model.at(40.0, -105.0);
        let reading = Measurement {
            lat: 40.0,
            lon: -105.0,
            unix: DEC_2026_NOON_UTC - 600,
            fof2: here.fof2 * 1.5,
            muf3000: Some(here.fof2 * 1.5 * here.m3000),
        };
        let fixed = model.clone().corrected(std::slice::from_ref(&reading));
        assert_eq!(fixed.corrections(), 1);
        let near = fixed.at(40.0, -105.0).fof2 / here.fof2;
        assert!((1.3..1.5).contains(&near), "{near}");
        let far = fixed.at(-40.0, 60.0).fof2 / model.at(-40.0, 60.0).fof2;
        assert!((far - 1.0).abs() < 0.01, "{far}");
        // A reading a day old no longer counts.
        let stale = Measurement {
            unix: DEC_2026_NOON_UTC - 86_400,
            ..reading
        };
        assert_eq!(model.corrected(&[stale]).corrections(), 0);
    }
}
