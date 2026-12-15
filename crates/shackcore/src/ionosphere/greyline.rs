//! The greyline: the short peaks on the low bands at sunrise and sunset.
//!
//! Absorption by the sun's angle (in [`super::predict`]) already explains why a low-band path
//! opens as its D-layer crossings go dark. It doesn't explain the short, sharp peaks operators
//! hear right at sunrise or sunset at one end of a dark path, which monthly-median programs
//! (VOACAP, ITU-R P.533) leave out. This module adds them, from what low-band operators have
//! reported over decades:
//!
//! - **How much:** 6 to 10 dB, put down to the tilt of the ionosphere at the terminator and
//!   combined E and F refraction (N4KG; ON4UN's *Low-Band DXing*; VE2GCE, 2024).
//! - **How long**, growing with frequency: a few minutes on 160 m, 10 to 20 on 80 m, 30 to 60
//!   on 40 m (N4KG; QST, November 1992; W4DGH).
//! - **When:** on 80 m the peak builds to sunrise; on 40 m it comes about half an hour after
//!   it. At sunset the peaks come before it (N4KG, W4DGH).
//! - **Which way:** at sunrise the signals that peak come from the west, at sunset from the
//!   east: the path runs away from the sun, into the dark (N4KG).
//! - **Only into the dark:** the rest of the path must be dark. 160 m is the least reliable
//!   and some days shows no peak at all (QST 1992; G0KYA, RadCom 2002 and 2006).
//!
//! Each end's peak is a bell curve in time about the event, shifted by the band's offset,
//! scaled by how well the path points away from the sun and by how dark the rest of the
//! path is. When both ends are at their sunrise or sunset (a mutual greyline), the weaker
//! adds at half weight. On 20 m and up the greyline is mainly a matter of the MUF, which the
//! model already follows, so the peak tapers away by 15 m.
//!
//! [`windows`] looks ahead for the times this lifts a path, so the Logbook can say "80 m to
//! VK3DCL, 16:37 to 17:07 UTC, your sunrise". The times of sunrise and sunset come straight
//! from the sun's hour angle, so this costs next to nothing, even across a world map.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::{EARTH_RADIUS_KM as A, along, bearing, distance_km, sun};

/// The sun's zenith angle at official sunrise and sunset (degrees): its top edge on the
/// horizon, allowing for refraction.
const HORIZON_ZENITH: f64 = 90.833;

/// A peak this strong or more (dB) counts as a greyline window.
pub const WINDOW_DB: f64 = 2.0;

/// How finely [`windows`] looks (seconds).
const WINDOW_STEP: i64 = 120;

/// The F2 height (km) and longest hop (km) [`windows`] assumes. The full model's routes can
/// differ a little, but the ends, which decide the timing, are the same.
const WINDOW_F2_KM: f64 = 300.0;
const WINDOW_MAX_HOP_KM: f64 = 4000.0;
/// The height (km) of the D layer, where a ray is absorbed.
pub(crate) const D_HEIGHT: f64 = 90.0;

/// The timing and size of the peak on one frequency.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    /// Minutes after sunrise the peak comes (and the same before sunset).
    pub offset_min: f64,
    /// Its spread (minutes, one standard deviation): a window is about ±1.2 of these.
    pub sigma_min: f64,
    /// Its height (dB) when the path points straight away from the sun into the dark.
    pub peak_db: f64,
}

/// (MHz, offset, spread, peak), between which [`params`] interpolates on a log scale.
const TABLE: [(f64, f64, f64, f64); 8] = [
    (1.85, 0.0, 6.0, 8.0),
    (3.6, 5.0, 10.0, 8.0),
    (5.36, 15.0, 16.0, 7.0),
    (7.1, 30.0, 22.0, 6.0),
    (10.12, 40.0, 30.0, 4.5),
    (14.1, 45.0, 40.0, 3.0),
    (18.1, 45.0, 45.0, 1.5),
    (21.1, 45.0, 45.0, 0.0),
];

/// The peak's timing and size on a frequency (MHz).
pub fn params(mhz: f64) -> Params {
    let at = |(_, offset_min, sigma_min, peak_db): (f64, f64, f64, f64)| Params {
        offset_min,
        sigma_min,
        peak_db,
    };
    let lf = mhz.max(0.1).ln();
    if lf <= TABLE[0].0.ln() {
        return at(TABLE[0]);
    }
    for w in TABLE.windows(2) {
        let (a, b) = (w[0], w[1]);
        if lf <= b.0.ln() {
            let t = (lf - a.0.ln()) / (b.0.ln() - a.0.ln());
            let mix = |x: f64, y: f64| x + (y - x) * t;
            return Params {
                offset_min: mix(a.1, b.1),
                sigma_min: mix(a.2, b.2),
                peak_db: mix(a.3, b.3),
            };
        }
    }
    at(TABLE[TABLE.len() - 1])
}

/// Minutes from a place's nearest sunrise and sunset (positive after it), or `None` where
/// the sun doesn't rise or set that day (polar day or night).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SunClock {
    pub since_sunrise: Option<f64>,
    pub since_sunset: Option<f64>,
}

/// An angle (degrees) brought into −180 to 180.
fn wrap180(deg: f64) -> f64 {
    (deg + 180.0).rem_euclid(360.0) - 180.0
}

/// When sunrise and sunset are at a place, from the subsolar point: the sun is on the
/// horizon at the hour angle ±h0, where cos h0 = (cos 90.833° − sin φ sin δ) / (cos φ cos δ),
/// and the hour angle moves a degree every four minutes. The declination is taken as fixed
/// over the day, which moves the times by under a minute.
pub fn sun_clock(lat: f64, lon: f64, subsolar: (f64, f64)) -> SunClock {
    let (p, d) = (lat.to_radians(), subsolar.0.to_radians());
    let cos_h0 = (HORIZON_ZENITH.to_radians().cos() - p.sin() * d.sin()) / (p.cos() * d.cos());
    if !(-1.0..=1.0).contains(&cos_h0) {
        return SunClock::default();
    }
    let h0 = cos_h0.acos().to_degrees();
    // The local hour angle: 0 at local noon, positive in the afternoon.
    let h = wrap180(lon - subsolar.1);
    SunClock {
        since_sunrise: Some(wrap180(h + h0) * 4.0),
        since_sunset: Some(wrap180(h - h0) * 4.0),
    }
}

/// One end of a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum GreylineEnd {
    /// The starting place: usually your station.
    From,
    /// The far end.
    To,
}

/// Sunrise or sunset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum SunEvent {
    Sunrise,
    Sunset,
}

/// One end's share of the peak on a frequency.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    pub end: GreylineEnd,
    pub event: SunEvent,
    /// Minutes from the event (positive after it).
    pub minutes: f64,
    pub db: f64,
}

/// What decides one end's peak, whatever the frequency.
#[derive(Debug, Clone, Copy, PartialEq)]
struct EndSun {
    end: GreylineEnd,
    clock: SunClock,
    /// 0.3 with the path pointing at the sun, 1 pointing straight away from it.
    direction: f64,
    /// 0 with any of the rest of the path in daylight, 1 with all of it dark.
    darkness: f64,
}

fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The sun at both ends of one route, worked out once for all frequencies.
#[derive(Debug, Clone, PartialEq)]
pub struct PathSun {
    ends: [EndSun; 2],
}

impl PathSun {
    /// The sun at the ends of a route from `from` to `to`, whose D-layer crossings are
    /// `crossings` (in order from `from`), when the sun is overhead at `subsolar`.
    pub fn new(
        subsolar: (f64, f64),
        from: (f64, f64),
        to: (f64, f64),
        crossings: &[(f64, f64)],
    ) -> Self {
        Self::with_headings(
            subsolar,
            (from, bearing(from, to)),
            (to, bearing(to, from)),
            crossings,
        )
    }

    /// As [`PathSun::new`], for a route that leaves each end on a heading of its own (degrees
    /// from true north): a long path, or one that bends on the way.
    pub fn with_headings(
        subsolar: (f64, f64),
        from: ((f64, f64), f64),
        to: ((f64, f64), f64),
        crossings: &[(f64, f64)],
    ) -> Self {
        let ((from, from_heading), (to, to_heading)) = (from, to);
        let elevation = |p: &(f64, f64)| 90.0 - sun::zenith(p.0, p.1, subsolar);
        let n = crossings.len();
        let end =
            |end: GreylineEnd, here: (f64, f64), heading: f64, there: (f64, f64), skip: usize| {
                // The ray leaves away from the sun at sunrise (west) and at sunset (east). A
                // floor is kept because ON4UN reports peaks on paths at right angles to the
                // terminator too.
                let off_sun = (heading - bearing(here, subsolar)).to_radians();
                let direction = 0.3 + 0.7 * (1.0 - off_sun.cos()) / 2.0;
                // The highest sun over the crossings other than this end's own, which is in
                // twilight by definition at its sunrise or sunset. Twilight at the far end gives
                // a part value, so a mutual greyline still counts.
                let highest = crossings
                    .iter()
                    .enumerate()
                    .filter(|&(i, _)| i != skip || n == 1)
                    .map(|(_, p)| elevation(p))
                    .fold(elevation(&there), f64::max);
                EndSun {
                    end,
                    clock: sun_clock(here.0, here.1, subsolar),
                    direction,
                    darkness: smoothstep(8.0, -4.0, highest),
                }
            };
        Self {
            ends: [
                end(GreylineEnd::From, from, from_heading, to, 0),
                end(GreylineEnd::To, to, to_heading, from, n.saturating_sub(1)),
            ],
        }
    }

    /// Each end's share of the peak on a frequency (MHz), strongest first; ends adding
    /// nothing are left out.
    pub fn parts(&self, mhz: f64) -> Vec<Part> {
        let p = params(mhz);
        if p.peak_db <= 0.0 {
            return Vec::new();
        }
        let bell = |x: f64| (-0.5 * x * x).exp();
        let mut parts: Vec<Part> = self
            .ends
            .iter()
            .filter_map(|e| {
                let rise = e
                    .clock
                    .since_sunrise
                    .map(|m| (SunEvent::Sunrise, m, bell((m - p.offset_min) / p.sigma_min)));
                let set = e
                    .clock
                    .since_sunset
                    .map(|m| (SunEvent::Sunset, m, bell((m + p.offset_min) / p.sigma_min)));
                let (event, minutes, timing) = [rise, set]
                    .into_iter()
                    .flatten()
                    .max_by(|a, b| a.2.total_cmp(&b.2))?;
                let db = p.peak_db * timing * e.direction * e.darkness;
                (db >= 0.05).then_some(Part {
                    end: e.end,
                    event,
                    minutes,
                    db,
                })
            })
            .collect();
        parts.sort_by(|a, b| b.db.total_cmp(&a.db));
        parts
    }

    /// The greyline's lift to the signal on a frequency (dB).
    pub fn gain_db(&self, mhz: f64) -> f64 {
        combine(&self.parts(mhz))
    }
}

fn combine(parts: &[Part]) -> f64 {
    match parts {
        [] => 0.0,
        [one] => one.db,
        [a, b, ..] => a.db + 0.5 * b.db,
    }
}

/// Where along a path (as fractions of its length) the rays of an `hops`-hop mode, leaving
/// at `elevation` degrees, pass through the D layer: two to a hop, a little in from each end
/// of it.
pub(crate) fn crossing_fractions(distance: f64, hops: u32, elevation: f64) -> Vec<f64> {
    if distance < 1.0 {
        return vec![0.0];
    }
    let hop_km = distance / f64::from(hops);
    let e = elevation.to_radians();
    let i = (A * e.cos() / (A + D_HEIGHT)).clamp(-1.0, 1.0).asin();
    let into = ((std::f64::consts::FRAC_PI_2 - e - i) * A).clamp(0.0, hop_km / 2.0);
    (0..hops)
        .flat_map(|h| {
            let start = f64::from(h) * hop_km;
            [start + into, start + hop_km - into]
        })
        .map(|km| km / distance)
        .collect()
}

/// The places [`crossing_fractions`] gives, along the great circle from `from` to `to`.
pub(crate) fn crossing_points(
    from: (f64, f64),
    to: (f64, f64),
    hops: u32,
    elevation: f64,
) -> Vec<(f64, f64)> {
    crossing_fractions(distance_km(from, to), hops, elevation)
        .into_iter()
        .map(|f| along(from, to, f))
        .collect()
}

/// A stretch of time when the greyline lifts a path on one frequency.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    /// Unix seconds.
    pub start: i64,
    pub peak: i64,
    pub end: i64,
    /// The lift at the peak (dB).
    pub gain_db: f64,
    /// The end whose sunrise or sunset gives the most, and how.
    pub at: GreylineEnd,
    pub event: SunEvent,
    /// Whether the other end adds to it (1 dB or more): a mutual greyline.
    pub both_ends: bool,
}

/// The greyline windows from `from` to `to` on a frequency (MHz) between two Unix times,
/// found every two minutes. A window already open at the start begins there, and one still
/// open at the end stops there.
pub fn windows(from: (f64, f64), to: (f64, f64), mhz: f64, t0: i64, t1: i64) -> Vec<Span> {
    if params(mhz).peak_db <= 0.0 {
        return Vec::new();
    }
    let distance = distance_km(from, to);
    let hops = (distance / WINDOW_MAX_HOP_KM).ceil().max(1.0) as u32;
    let elevation = super::predict::elevation(distance / f64::from(hops), WINDOW_F2_KM).max(3.0);
    let crossings = crossing_points(from, to, hops, elevation);
    let mut out = Vec::new();
    let mut open: Option<(i64, i64, f64, Vec<Part>)> = None;
    let mut t = t0;
    loop {
        let parts = if t <= t1 {
            PathSun::new(sun::subsolar(t), from, to, &crossings).parts(mhz)
        } else {
            Vec::new()
        };
        let gain = combine(&parts);
        if gain >= WINDOW_DB {
            match &mut open {
                None => open = Some((t, t, gain, parts)),
                Some((_, peak, best, best_parts)) if gain > *best => {
                    (*peak, *best, *best_parts) = (t, gain, parts);
                }
                Some(_) => {}
            }
        } else if let Some((start, peak, gain_db, parts)) = open.take() {
            out.push(Span {
                start,
                peak,
                end: (t - WINDOW_STEP).min(t1).max(start),
                gain_db,
                at: parts[0].end,
                event: parts[0].event,
                both_ends: parts.get(1).is_some_and(|p| p.db >= 1.0),
            });
        }
        if t > t1 {
            break;
        }
        t += WINDOW_STEP;
    }
    out
}

/// A greyline window on a path, for the forecast.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct GreylineWindow {
    pub band: String,
    /// When it opens, peaks and closes (UTC, ISO 8601).
    pub start: String,
    pub peak: String,
    pub end: String,
    /// The lift at the peak (dB), on top of the model's usual signal.
    pub gain_db: f64,
    /// The end whose sunrise or sunset gives the most, and which.
    pub at: GreylineEnd,
    pub event: SunEvent,
    /// Whether the other end is at its sunrise or sunset too (a mutual greyline).
    pub both_ends: bool,
    /// The chance (0 to 100 %) of a usable signal on the band at the peak, from the full
    /// model with the lift included.
    pub reliability: u8,
    /// The same without the lift: the difference is what the window adds. A window on a
    /// band that is wide open anyway adds little.
    pub reliability_without: u8,
}

#[cfg(test)]
mod tests {
    use super::*;

    const NELSON: (f64, f64) = (-41.27, 173.28);
    const HEALESVILLE: (f64, f64) = (-37.65, 145.54);
    const LONDON: (f64, f64) = (51.5, -0.13);
    /// 2026-12-07 00:00 UTC.
    const DEC_7: i64 = 1_796_601_600;

    fn hhmm(t: i64) -> String {
        let s = t.rem_euclid(86_400);
        format!("{:02}:{:02}", s / 3600, (s % 3600) / 60)
    }

    #[test]
    fn sunrise_at_greenwich_in_midsummer() {
        // Published: 04:43 BST (03:43 UTC) on 21 June 2026.
        let june21 = 1_782_000_000; // 2026-06-21 00:00 UTC
        let t = (june21..june21 + 86_400)
            .step_by(60)
            .find(|&t| {
                sun_clock(51.4769, 0.0, sun::subsolar(t))
                    .since_sunrise
                    .is_some_and(|m| (0.0..1.0).contains(&m))
            })
            .unwrap();
        assert_eq!(hhmm(t), "03:43", "{}", hhmm(t));
    }

    #[test]
    fn no_sunrise_in_polar_night() {
        let c = sun_clock(85.0, 0.0, sun::subsolar(DEC_7));
        assert_eq!(c, SunClock::default());
    }

    #[test]
    fn the_peak_narrows_and_moves_with_frequency() {
        let (p160, p80, p40, p20, p10) = (
            params(1.85),
            params(3.6),
            params(7.1),
            params(14.1),
            params(28.3),
        );
        assert!(p160.sigma_min < p80.sigma_min && p80.sigma_min < p40.sigma_min);
        assert!(p40.offset_min > p80.offset_min);
        assert!(p20.peak_db < p40.peak_db);
        assert_eq!(p10.peak_db, 0.0);
    }

    #[test]
    fn crossings_sit_in_from_each_end_of_a_hop() {
        // One 2,400 km hop leaving at 8°: the ray reaches the D layer a few hundred km out.
        let f = crossing_fractions(2400.0, 1, 8.0);
        assert_eq!(f.len(), 2);
        assert!((0.1..0.4).contains(&f[0]), "{f:?}");
        assert!((f[0] + f[1] - 1.0).abs() < 1e-9);
        // Straight up, both are at the start.
        assert!(crossing_fractions(100.0, 1, 89.0)[0] < 0.05);
    }

    #[test]
    fn eighty_metres_peaks_at_nelson_sunrise_towards_dark_victoria() {
        // At Nelson's sunrise the path to Victoria points west, away from the sun, and
        // Victoria is still dark: the textbook sunrise peak. The same at Healesville's
        // sunset, pointing east into the dark over New Zealand.
        let w = windows(NELSON, HEALESVILLE, 3.6, DEC_7, DEC_7 + 86_400);
        let rise = w
            .iter()
            .find(|s| s.at == GreylineEnd::From && s.event == SunEvent::Sunrise)
            .unwrap_or_else(|| panic!("{w:?}"));
        let minutes = (rise.end - rise.start) / 60;
        assert!((10..=40).contains(&minutes), "{minutes} min");
        assert!(rise.gain_db > 5.0);
        // Nelson's sunrise is about 16:55 UTC in early December.
        let clock = sun_clock(NELSON.0, NELSON.1, sun::subsolar(rise.peak));
        assert!(clock.since_sunrise.unwrap().abs() < 15.0, "{clock:?}");
        assert!(
            w.iter()
                .any(|s| s.at == GreylineEnd::To && s.event == SunEvent::Sunset),
            "{w:?}"
        );
    }

    #[test]
    fn no_peak_into_the_sun() {
        // At Healesville's sunrise Nelson, east and towards the sun, is already in daylight.
        let t = (DEC_7..DEC_7 + 86_400)
            .step_by(60)
            .find(|&t| {
                sun_clock(HEALESVILLE.0, HEALESVILLE.1, sun::subsolar(t))
                    .since_sunrise
                    .is_some_and(|m| (5.0..6.0).contains(&m))
            })
            .unwrap();
        let points = crossing_points(NELSON, HEALESVILLE, 1, 8.0);
        let parts = PathSun::new(sun::subsolar(t), NELSON, HEALESVILLE, &points).parts(3.6);
        let from_vk: f64 = parts
            .iter()
            .filter(|p| p.end == GreylineEnd::To)
            .map(|p| p.db)
            .sum();
        assert!(from_vk < 0.5, "{parts:?}");
    }

    #[test]
    fn nelson_and_london_on_eighty_in_december_share_a_greyline() {
        // New Zealand's sunset and Britain's sunrise fall close together in December: the
        // classic ZL to G short path on 80 m.
        let w = windows(NELSON, LONDON, 3.6, DEC_7, DEC_7 + 86_400);
        assert!(w.iter().any(|s| s.both_ends), "{w:?}");
    }

    #[test]
    fn ten_metres_has_no_greyline_peak() {
        assert!(windows(NELSON, HEALESVILLE, 28.3, DEC_7, DEC_7 + 86_400).is_empty());
    }
}
