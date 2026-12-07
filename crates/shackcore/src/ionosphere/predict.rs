//! What a path can do: its MUF and LUF, and for each amateur band the chance of a usable
//! signal, in the way VOACAP's "REL" is meant, worked out simply.
//!
//! - **MUF.** The F2 layer's MUF for the hop length, at the control points ITU-R P.533 uses
//!   (the middle of a one-hop path; a half hop in from each end of a longer one), from foF2
//!   and M(3000)F2 by the P.1240 formula; on paths up to 2000 km the E layer's MUF too. The
//!   operational MUF varies from day to day around this median: it is above it on half the
//!   days, above 0.85 × it on nine days in ten, above 1.15 × it on one in ten.
//! - **Signal.** A budget for a reference station (100 W, antennas of 2 dBi each end): free
//!   space loss over the hops, D-layer absorption by day (George and Bradley's form, scaled
//!   like P.533's) where each hop's rays pass through the D layer, a little in from each end
//!   of the hop, 2 dB for each ground reflection, and P.533's 9 dB of other losses,
//!   against ITU-R P.372 noise at the receiver (see [`super::noise`]): atmospheric noise
//!   from lightning for the place, season and local time, with rural man-made and galactic
//!   noise. The signal-to-noise ratio needed depends on the mode. The ratio varies by about
//!   7 dB from day to day.
//! - **Greyline.** The low-band peak at sunrise or sunset at one end of a dark path (see
//!   [`super::greyline`]), added to the signal.
//! - **Reliability** is the chance the band is below the MUF times the chance the signal is
//!   good enough, as a percentage.
//!
//! The constants are gathered at the top so they can be tuned against what is heard.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::greyline::{self, PathSun};
use super::noise::Site;
use super::{EARTH_RADIUS_KM as A, Grid, Model, along, distance_km};

/// Transmitter power (dBW): 100 W.
const POWER_DBW: f64 = 20.0;
/// Gain of each antenna (dBi): a dipole or vertical at a sensible height.
const ANTENNA_DBI: f64 = 2.0;
/// Losses P.533 adds for everything else (dB).
const OTHER_LOSS_DB: f64 = 9.0;
/// Loss at each ground reflection between hops (dB).
const GROUND_LOSS_DB: f64 = 2.0;
/// Day-to-day spread of the signal-to-noise ratio (dB, one standard deviation).
const SNR_SPREAD_DB: f64 = 7.0;
/// Noon absorption at the D layer, before the angle and frequency are allowed for
/// (P.533's "ATnoon", taken as one value for the world). Set so that, by day in summer,
/// 80 m works short range (NVIS) but not much past 500 km, while 20 m long-haul stays open.
const NOON_ABSORPTION: f64 = 450.0;
/// The most a ray's slant through the D layer multiplies its absorption. The plain secant
/// law overstates it for the shallowest rays, which would close 20 m long-haul paths by day.
const MAX_ABSORPTION_SLANT: f64 = 2.5;
/// The same limit on how much the E layer's slant raises the frequency it turns back. A
/// shallow ray the E layer does turn back isn't lost: it goes on in mixed E and F hops,
/// which this model doesn't trace one by one.
const MAX_SCREENING_SLANT: f64 = 2.5;
/// The longest hop P.533 allows (km).
const MAX_HOP_KM: f64 = 4000.0;
/// Paths up to this long (km) may go by the E layer.
const MAX_E_KM: f64 = 2000.0;
/// Heights (km): the D layer, and the E layer's reflection.
const D_HEIGHT: f64 = greyline::D_HEIGHT;
const E_HEIGHT: f64 = 110.0;
/// The day-to-day spread of the MUF: decile factors.
const MUF_LOWER_DECILE: f64 = 0.85;
const MUF_UPPER_DECILE: f64 = 1.15;

/// The bands predicted, with the frequency used for each (MHz).
pub const BANDS: [(&str, f64); 11] = [
    ("160m", 1.85),
    ("80m", 3.6),
    ("60m", 5.36),
    ("40m", 7.1),
    ("30m", 10.12),
    ("20m", 14.1),
    ("17m", 18.1),
    ("15m", 21.1),
    ("12m", 24.94),
    ("10m", 28.3),
    ("6m", 50.15),
];

/// The frequency used for a band ("20m"), if it is one of [`BANDS`].
pub fn band_mhz(band: &str) -> Option<f64> {
    BANDS.iter().find(|(b, _)| *b == band).map(|(_, f)| *f)
}

/// What kind of signal: it sets the bandwidth and the signal-to-noise ratio needed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Voice: 2.7 kHz, needing 6 dB.
    #[default]
    Ssb,
    /// Morse by ear: 500 Hz, needing 0 dB.
    Cw,
    /// FT8 and the like: −20 dB in 2.5 kHz.
    Ft8,
}

impl Mode {
    fn bandwidth_db(self) -> f64 {
        10.0 * match self {
            Self::Ssb => 2700.0_f64,
            Self::Cw => 500.0,
            Self::Ft8 => 2500.0,
        }
        .log10()
    }

    fn required_snr(self) -> f64 {
        match self {
            Self::Ssb => 6.0,
            Self::Cw => 0.0,
            Self::Ft8 => -20.0,
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text.to_ascii_lowercase().as_str() {
            "ssb" | "phone" => Some(Self::Ssb),
            "cw" => Some(Self::Cw),
            "ft8" | "ft4" | "digital" | "data" => Some(Self::Ft8),
            _ => None,
        }
    }
}

/// The layer that carries the highest frequencies on a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub enum Layer {
    E,
    F2,
}

/// One band's prospects on a path.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct BandOutlook {
    pub band: String,
    /// The chance (0 to 100 %) of a usable signal.
    pub reliability: u8,
    /// The median signal-to-noise ratio (dB, in the mode's bandwidth), when the band is
    /// below the MUF.
    pub snr: Option<f64>,
    /// The lift the greyline gives (dB, already in `reliability` and `snr`), when it is 1 dB
    /// or more.
    #[serde(default)]
    pub greyline: Option<f64>,
}

/// A path's prospects at one moment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct PathOutlook {
    /// When (UTC, ISO 8601).
    pub time: String,
    /// The median MUF (MHz).
    pub muf: f64,
    /// The lowest frequency a usable signal is likely on (MHz), if any below the MUF.
    pub luf: Option<f64>,
    /// The layer carrying the MUF, and how many hops.
    pub layer: Layer,
    pub hops: u32,
    /// The take-off angle (degrees).
    pub elevation: f64,
    pub bands: Vec<BandOutlook>,
}

/// One way the signal could go: by the E layer in one hop, or by the F2 layer in `hops`.
struct Route {
    layer: Layer,
    hops: u32,
    /// The median MUF of this route (MHz).
    muf: f64,
    /// Below this the E layer stops the signal reaching the F2 layer (MHz); 0 for E routes.
    screened_below: f64,
    /// Free-space path length (km).
    slant_km: f64,
    /// Σ over the D-layer crossings of the absorption factor, to be divided by
    /// (f + fH)^1.98 + 10.2.
    absorption: f64,
    gyro: f64,
    elevation: f64,
    /// The noise where the signal is heard.
    noise: Site,
    /// The sun at the ends, for the greyline.
    sun: PathSun,
    /// Whether the greyline's lift counts (off only to see what it adds).
    greyline: bool,
}

impl Route {
    fn snr(&self, mhz: f64, mode: Mode) -> f64 {
        let free_space = 32.45 + 20.0 * mhz.log10() + 20.0 * self.slant_km.max(1.0).log10();
        let absorption = self.absorption / ((mhz + self.gyro).powf(1.98) + 10.2);
        let loss =
            free_space + absorption + GROUND_LOSS_DB * f64::from(self.hops - 1) + OTHER_LOSS_DB
                - 2.0 * ANTENNA_DBI;
        let lift = if self.greyline {
            self.sun.gain_db(mhz)
        } else {
            0.0
        };
        let signal = POWER_DBW - loss + lift;
        signal - self.noise.dbw_per_hz(mhz) - mode.bandwidth_db()
    }

    /// The chance (0 to 1) of a usable signal on this route.
    fn chance(&self, mhz: f64, mode: Mode) -> f64 {
        let below_muf = {
            let z = (self.muf / mhz).ln();
            let spread = if z >= 0.0 {
                (1.0 / MUF_LOWER_DECILE).ln()
            } else {
                MUF_UPPER_DECILE.ln()
            } / 1.2816;
            normal_cdf(z / spread)
        };
        let through_e = if self.screened_below > 0.0 {
            normal_cdf((mhz / self.screened_below).ln() / 0.08)
        } else {
            1.0
        };
        let strong_enough = normal_cdf((self.snr(mhz, mode) - mode.required_snr()) / SNR_SPREAD_DB);
        below_muf * through_e * strong_enough
    }
}

/// The standard normal cumulative distribution (Abramowitz and Stegun 7.1.26).
fn normal_cdf(x: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.231_641_9 * x.abs());
    let d = 0.398_942_3 * (-x * x / 2.0).exp();
    let p = d
        * t
        * (0.319_381_5 + t * (-0.356_563_8 + t * (1.781_478 + t * (-1.821_256 + t * 1.330_274))));
    if x >= 0.0 { 1.0 - p } else { p }
}

/// The take-off angle (degrees) for a hop of `hop_km` reflecting at `height` km.
pub(super) fn elevation(hop_km: f64, height: f64) -> f64 {
    let theta = hop_km / (2.0 * A);
    if theta < 1e-6 {
        return 90.0;
    }
    ((theta.cos() - A / (A + height)) / theta.sin())
        .atan()
        .to_degrees()
}

/// sec of the angle a ray leaving at `elevation` meets a layer `height` km up (at most 5).
fn secant_at(elevation: f64, height: f64) -> f64 {
    let s = (A / (A + height)) * elevation.to_radians().cos();
    (1.0 / (1.0 - s * s).max(1e-6).sqrt()).min(5.0)
}

/// The length (km) of one hop's ray, up and down.
fn hop_slant_km(hop_km: f64, height: f64) -> f64 {
    let theta = hop_km / (2.0 * A);
    let r = A + height;
    2.0 * (r * r + A * A - 2.0 * A * r * theta.cos()).max(0.0).sqrt()
}

/// ITU-R P.1240: the MUF (MHz) of an F2 hop of `hop_km`, and the longest hop (km) the layer
/// allows, at a control point.
fn f2_muf(p: &super::Point, hop_km: f64) -> (f64, f64) {
    let x = (p.fof2 / p.foe).max(2.0);
    let m = p.m3000;
    let b = m - 0.124 + (m * m - 4.0) * (0.0215 + 0.005 * (7.854 / x - 1.9635).sin());
    let dmax = (4780.0
        + (12610.0 + 2140.0 / x.powi(2) - 49720.0 / x.powi(4) + 688_900.0 / x.powi(6))
            * (1.0 / b - 0.303))
        .clamp(1500.0, MAX_HOP_KM);
    let cd = |d: f64| {
        let z = 1.0 - 2.0 * d / dmax;
        0.74 - 0.591 * z - 0.424 * z.powi(2) - 0.090 * z.powi(3)
            + 0.088 * z.powi(4)
            + 0.181 * z.powi(5)
            + 0.096 * z.powi(6)
    };
    let d = hop_km.min(dmax);
    let muf = (1.0 + cd(d) / cd(3000.0_f64.min(dmax)) * (b - 1.0)) * p.fof2
        + p.gyro / 2.0 * (1.0 - d / dmax);
    (muf, dmax)
}

/// The absorption factor of a D-layer crossing at the sun's zenith angle `zenith`.
fn absorption_factor(zenith: f64, r12: f64) -> f64 {
    let day = (0.881 * zenith).to_radians().cos().max(0.0).powf(1.3);
    (1.0 + 0.0067 * r12) * NOON_ABSORPTION * (day + 0.02)
}

/// Extra hops tried beyond the fewest the F2 layer allows: steeper rays get through the E
/// layer by day where the shallowest are turned back, at the cost of a ground reflection.
const EXTRA_HOPS: u32 = 2;
/// The longest path (km) tried by the E layer, in hops of up to [`MAX_E_KM`].
const MAX_E_PATH_KM: f64 = 4.0 * MAX_E_KM;

/// The routes a signal from `tx` to `rx` could take: by the F2 layer in the fewest hops it
/// allows and in a hop or two more, and by the E layer on shorter paths.
fn routes(model: &Model, tx: (f64, f64), rx: (f64, f64)) -> Vec<Route> {
    let distance = distance_km(tx, rx);
    let at = |fraction: f64| along(tx, rx, fraction);
    let mid = at(0.5);
    let mid_point = model.at(mid.0, mid.1);
    let r12 = model.r12();
    let noise = Site::new(model.unix(), rx.0, rx.1);
    let subsolar = model.subsolar();
    let mut routes = Vec::with_capacity(EXTRA_HOPS as usize + 3);

    // The hops' middles, for the E layer's screening: foE.
    let middles = |hops: f64| -> Vec<f64> {
        (0..hops as usize)
            .map(|h| {
                let (lat, lon) = at((h as f64 + 0.5) / hops);
                super::model::foe_at(model.zenith(lat, lon), r12)
            })
            .collect()
    };
    // Where the rays pass through the D layer, two to a hop: the absorption factor summed over
    // them (each half a hop's worth), and the places, for the greyline. Absorption at the ends
    // of a hop is what changes at sunrise and sunset; a hop's middle can be dark while the
    // ray is already climbing through daylight at one end.
    let d_layer = |hops: f64, elevation: f64, sec_d: f64| -> (f64, Vec<(f64, f64)>) {
        let points: Vec<(f64, f64)> =
            greyline::crossing_fractions(distance, hops as u32, elevation)
                .into_iter()
                .map(at)
                .collect();
        let weight = hops / points.len() as f64;
        let absorption = points
            .iter()
            .map(|&(lat, lon)| weight * sec_d * absorption_factor(model.zenith(lat, lon), r12))
            .sum();
        (absorption, points)
    };

    // F2.
    let (_, dmax) = f2_muf(&mid_point, distance);
    let fewest = (distance / dmax).ceil().max(1.0) as u32;
    for hops in fewest..=fewest + EXTRA_HOPS {
        let hops = f64::from(hops);
        let hop_km = distance / hops;
        let controls: Vec<super::Point> = if hops <= 1.0 || distance < 1.0 {
            vec![mid_point]
        } else {
            let f = hop_km / 2.0 / distance;
            [at(f), at(1.0 - f)]
                .iter()
                .map(|&(lat, lon)| model.at(lat, lon))
                .collect()
        };
        let muf = controls
            .iter()
            .map(|p| f2_muf(p, hop_km).0)
            .fold(f64::INFINITY, f64::min);
        let n = controls.len() as f64;
        let m = controls.iter().map(|p| p.m3000).sum::<f64>() / n;
        let height = (1490.0 / (m + 0.1) - 176.0).clamp(200.0, 450.0);
        let elev = elevation(hop_km, height);
        let sec_d = secant_at(elev, D_HEIGHT).min(MAX_ABSORPTION_SLANT);
        let sec_e = secant_at(elev, E_HEIGHT).min(MAX_SCREENING_SLANT);
        let (absorption, points) = d_layer(hops, elev, sec_d);
        // Each hop crosses the E layer at both ends; its foE at the hop's middle stands for
        // both.
        let screen = middles(hops)
            .into_iter()
            .map(|foe| foe * sec_e)
            .fold(0.0, f64::max);
        routes.push(Route {
            layer: Layer::F2,
            hops: hops as u32,
            muf,
            screened_below: screen,
            slant_km: hops * hop_slant_km(hop_km, height),
            absorption,
            gyro: controls.iter().map(|p| p.gyro).sum::<f64>() / n,
            elevation: elev,
            noise,
            sun: PathSun::new(subsolar, tx, rx, &points),
            greyline: true,
        });
        if distance < 1.0 {
            break;
        }
    }

    // E, in hops of up to 2000 km.
    if distance <= MAX_E_PATH_KM {
        let hops = (distance / MAX_E_KM).ceil().max(1.0);
        let hop_km = distance / hops;
        let elev = elevation(hop_km, E_HEIGHT);
        let sec_e = secant_at(elev, E_HEIGHT);
        let sec_d = secant_at(elev, D_HEIGHT).min(MAX_ABSORPTION_SLANT);
        // The E layer's MUF is set by its weakest hop.
        let muf = middles(hops)
            .into_iter()
            .map(|foe| foe * sec_e)
            .fold(f64::INFINITY, f64::min);
        let (absorption, points) = d_layer(hops, elev, sec_d);
        routes.push(Route {
            layer: Layer::E,
            hops: hops as u32,
            muf,
            screened_below: 0.0,
            slant_km: hops * hop_slant_km(hop_km, E_HEIGHT),
            absorption,
            gyro: mid_point.gyro,
            elevation: elev,
            noise,
            sun: PathSun::new(subsolar, tx, rx, &points),
            greyline: true,
        });
    }
    routes
}

/// The chance (0 to 100 %) of a usable signal from `tx` to `rx` on a frequency.
pub fn reliability(model: &Model, tx: (f64, f64), rx: (f64, f64), mhz: f64, mode: Mode) -> f64 {
    let routes = routes(model, tx, rx);
    100.0
        * routes
            .iter()
            .map(|r| r.chance(mhz, mode))
            .fold(0.0, f64::max)
}

/// The chance (0 to 100 %) of a usable signal on a frequency with the greyline's lift and
/// without it: the difference is what sunrise or sunset at the ends adds just then.
pub fn reliability_with_greyline(
    model: &Model,
    tx: (f64, f64),
    rx: (f64, f64),
    mhz: f64,
    mode: Mode,
) -> (f64, f64) {
    let mut routes = routes(model, tx, rx);
    let best = |routes: &[Route]| {
        100.0
            * routes
                .iter()
                .map(|r| r.chance(mhz, mode))
                .fold(0.0, f64::max)
    };
    let with = best(&routes);
    for r in &mut routes {
        r.greyline = false;
    }
    (with, best(&routes))
}

/// A path's prospects at the model's moment.
pub fn outlook(model: &Model, tx: (f64, f64), rx: (f64, f64), mode: Mode) -> PathOutlook {
    let routes = routes(model, tx, rx);
    // The route with the highest MUF sets the path's MUF (the fewest F2 hops, or the E layer
    // on a short path by day).
    let best = routes
        .iter()
        .max_by(|a, b| a.muf.total_cmp(&b.muf))
        .expect("there is always an F2 route");
    let chance = |mhz: f64| {
        routes
            .iter()
            .map(|r| r.chance(mhz, mode))
            .fold(0.0, f64::max)
    };
    let bands = BANDS
        .iter()
        .map(|&(band, mhz)| {
            let open = routes.iter().filter(|r| mhz <= r.muf * MUF_UPPER_DECILE);
            // The greyline's lift on the route most likely to carry the band.
            let likeliest = routes
                .iter()
                .max_by(|a, b| a.chance(mhz, mode).total_cmp(&b.chance(mhz, mode)));
            BandOutlook {
                band: band.to_owned(),
                reliability: (chance(mhz) * 100.0).round() as u8,
                snr: open
                    .map(|r| r.snr(mhz, mode))
                    .reduce(f64::max)
                    .map(|s| s.round()),
                greyline: likeliest
                    .map(|r| r.sun.gain_db(mhz))
                    .filter(|&db| db >= 1.0)
                    .map(|db| (db * 10.0).round() / 10.0),
            }
        })
        .collect();
    // The LUF: the lowest frequency where the signal is good enough half the time.
    let luf = {
        let mut f = 1.0;
        let mut found = None;
        while f < best.muf {
            let ok = routes.iter().any(|r| {
                f <= r.muf && f >= r.screened_below && r.snr(f, mode) >= mode.required_snr()
            });
            if ok {
                found = Some((f * 10.0).round() / 10.0);
                break;
            }
            f *= 1.05;
        }
        found
    };
    PathOutlook {
        time: crate::pskreporter::iso_utc(model.unix()),
        muf: (best.muf * 10.0).round() / 10.0,
        luf,
        layer: best.layer,
        hops: best.hops,
        elevation: (best.elevation * 10.0).round() / 10.0,
        bands,
    }
}

/// A place, for the responses below.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct LatLon {
    pub lat: f64,
    pub lon: f64,
}

/// The MUF for a 3000 km hop around the world, at a moment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct MufMap {
    /// The moment (UTC, ISO 8601).
    pub time: String,
    /// The smoothed sunspot number used.
    pub r12: f64,
    /// How many ionosonde readings corrected the median maps (none for a time well ahead).
    pub corrected_by: usize,
    /// MUF(3000) (MHz), cell by cell.
    pub grid: Grid,
}

/// A path's prospects through a day, and now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct PathForecast {
    pub from: LatLon,
    pub to: LatLon,
    pub distance_km: f64,
    /// The bearing from `from` (degrees from true north).
    pub bearing: f64,
    pub mode: Mode,
    pub r12: f64,
    /// Now, corrected by the latest ionosonde readings.
    pub now: PathOutlook,
    /// Each hour of the UTC day (00 to 23), on the hour.
    pub hours: Vec<PathOutlook>,
    /// The greyline windows on the bands from 160 m to 17 m in the 24 hours from now (or
    /// through the UTC day asked for), soonest first: the times between whole hours when
    /// sunrise or sunset at one end lifts the path.
    #[serde(default)]
    pub greyline: Vec<greyline::GreylineWindow>,
}

/// The chance of a usable signal from one place to everywhere, on one band.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct CoverageMap {
    pub time: String,
    pub band: String,
    pub mode: Mode,
    pub from: LatLon,
    pub r12: f64,
    pub corrected_by: usize,
    /// Reliability (0 to 100 %), cell by cell.
    pub grid: Grid,
}

/// The MUF for a 3000 km hop (MHz) around the world.
pub fn muf_map(model: &Model) -> Grid {
    Grid::world(|lat, lon| model.at(lat, lon).muf3000())
}

/// The chance (0 to 100 %) of a usable signal from `tx` to everywhere, on a frequency.
pub fn coverage(model: &Model, tx: (f64, f64), mhz: f64, mode: Mode) -> Grid {
    Grid::world(|lat, lon| reliability(model, tx, (lat, lon), mhz, mode))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEC_2026_NOON_UTC: i64 = 1_796_126_400; // 2026-12-01 12:00 UTC
    const NELSON: (f64, f64) = (-41.27, 173.28);
    const LONDON: (f64, f64) = (51.5, -0.13);
    const SYDNEY: (f64, f64) = (-33.87, 151.21);

    fn rel(o: &PathOutlook, band: &str) -> u8 {
        o.bands.iter().find(|b| b.band == band).unwrap().reliability
    }

    #[test]
    fn the_p1240_muf_meets_its_end_points() {
        let p = super::super::Point {
            fof2: 8.0,
            m3000: 3.2,
            foe: 3.0,
            gyro: 1.2,
            zenith: 40.0,
        };
        // At 3000 km the MUF is (very nearly) foF2 × M(3000); straight up, foF2 + fH/2.
        let (at3000, _) = f2_muf(&p, 3000.0);
        assert!((at3000 / (8.0 * 3.2) - 1.0).abs() < 0.04, "{at3000}");
        let (vertical, _) = f2_muf(&p, 0.0);
        assert!((vertical - 8.6).abs() < 0.05, "{vertical}");
    }

    #[test]
    fn a_short_path_by_day_and_night() {
        // Nelson to Sydney, 2,200 km. Local noon (00 UTC): the higher bands open, 160 m
        // absorbed. Local midnight (12 UTC): the low bands open, 10 m closed.
        let noon = outlook(
            &Model::new(DEC_2026_NOON_UTC - 12 * 3600, 80.0),
            NELSON,
            SYDNEY,
            Mode::Ssb,
        );
        assert!(rel(&noon, "20m") > 60, "{noon:#?}");
        assert!(rel(&noon, "160m") < 10, "{noon:#?}");
        assert!(noon.muf > 14.0, "{noon:#?}");
        let midnight = outlook(
            &Model::new(DEC_2026_NOON_UTC, 80.0),
            NELSON,
            SYDNEY,
            Mode::Ssb,
        );
        assert!(rel(&midnight, "80m") > rel(&noon, "80m"), "{midnight:#?}");
        assert!(rel(&midnight, "10m") < 15, "{midnight:#?}");
        assert!(midnight.muf < noon.muf);
        assert!(midnight.luf.unwrap_or(0.0) < noon.luf.unwrap_or(99.0));
    }

    #[test]
    fn by_day_80m_is_short_range_and_20m_reaches_far() {
        // Nelson at 1 pm in midsummer (01 UTC, 7 December).
        let model = Model::new(1_796_605_200, 81.0);
        let christchurch = (-43.53, 172.64); // 250 km: NVIS
        let auckland = (-36.85, 174.76); // 650 km
        let tokyo = (35.7, 139.7);
        assert!(rel(&outlook(&model, NELSON, christchurch, Mode::Ssb), "80m") > 50);
        assert!(rel(&outlook(&model, NELSON, auckland, Mode::Ssb), "80m") < 10);
        assert!(rel(&outlook(&model, NELSON, SYDNEY, Mode::Ft8), "80m") < 5);
        assert!(rel(&outlook(&model, NELSON, tokyo, Mode::Ft8), "20m") > 70);
    }

    #[test]
    fn a_long_path_needs_several_hops_and_suits_ft8_best() {
        let model = Model::new(DEC_2026_NOON_UTC - 4 * 3600, 80.0);
        let ssb = outlook(&model, NELSON, LONDON, Mode::Ssb);
        assert!(ssb.hops >= 5, "{ssb:#?}");
        assert_eq!(ssb.layer, Layer::F2);
        let ft8 = outlook(&model, NELSON, LONDON, Mode::Ft8);
        for (a, b) in ssb.bands.iter().zip(&ft8.bands) {
            assert!(b.reliability >= a.reliability, "{a:?} {b:?}");
        }
        // 6 m doesn't go by F2 in this part of the cycle.
        assert!(rel(&ft8, "6m") < 5, "{ft8:#?}");
    }

    #[test]
    fn coverage_is_a_world_grid() {
        let model = Model::new(DEC_2026_NOON_UTC, 80.0);
        let grid = coverage(&model, NELSON, 14.1, Mode::Ft8);
        assert_eq!(grid.values.len(), 8100);
        assert!(grid.values.iter().all(|v| (0.0..=100.0).contains(v)));
        assert!(grid.max() > 50.0);
        let muf = muf_map(&model);
        assert!(
            muf.values.iter().all(|v| (2.0..=60.0).contains(v)),
            "{}",
            muf.max()
        );
    }
}
