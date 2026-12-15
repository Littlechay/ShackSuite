//! A light HF propagation model, in the spirit of VOACAP and ITU-R P.533 but much simpler:
//!
//! - [`antenna`]: the gain of typical antennas over real ground, by heading and angle;
//! - [`ccir`]: the CCIR monthly-median maps of foF2 and M(3000)F2 (ITU-R P.1239);
//! - [`igrf`]: the Earth's magnetic field, for the dip the maps need and the gyrofrequency;
//! - [`model`]: the ionosphere at a moment, corrected towards live ionosonde readings;
//! - [`predict`]: the MUF, LUF and the chance of a usable signal on each band for a path,
//!   and maps of them;
//! - [`greyline`]: the low-band peaks at sunrise and sunset, and when they come.
//!
//! It answers "which bands, when, and roughly how well", not signal strengths to the dB:
//! for that, VOACAP itself is the tool. Everything here is pure computation, without network.

pub mod antenna;
pub mod ccir;
pub mod greyline;
pub mod igrf;
pub mod model;
pub mod noise;
pub mod predict;
pub mod sun;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub use model::{Measurement, Model, Point};

/// The Earth's mean radius (km).
pub const EARTH_RADIUS_KM: f64 = 6371.0;

/// Great-circle distance (km) between two places given as (latitude, longitude) in degrees.
pub fn distance_km(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (la1, la2) = (a.0.to_radians(), b.0.to_radians());
    let dla = la2 - la1;
    let dlo = (b.1 - a.1).to_radians();
    let h = (dla / 2.0).sin().powi(2) + la1.cos() * la2.cos() * (dlo / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_KM * h.sqrt().clamp(0.0, 1.0).asin()
}

/// The initial bearing (degrees from true north, 0 to 360) of the great circle from `a` to
/// `b`.
pub fn bearing(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (la1, la2) = (a.0.to_radians(), b.0.to_radians());
    let dlo = (b.1 - a.1).to_radians();
    let y = dlo.sin() * la2.cos();
    let x = la1.cos() * la2.sin() - la1.sin() * la2.cos() * dlo.cos();
    y.atan2(x).to_degrees().rem_euclid(360.0)
}

/// The point `km` along the great circle that leaves `from` on `bearing` (degrees from true
/// north). Unlike [`along`], it is well behaved for any length, the antipode and beyond
/// included, so it can trace long paths and paths that bend at a waypoint.
pub fn destination(from: (f64, f64), bearing: f64, km: f64) -> (f64, f64) {
    let (la, lo) = (from.0.to_radians(), from.1.to_radians());
    let (b, d) = (bearing.to_radians(), km / EARTH_RADIUS_KM);
    let la2 = (la.sin() * d.cos() + la.cos() * d.sin() * b.cos())
        .clamp(-1.0, 1.0)
        .asin();
    let lo2 = lo + (b.sin() * d.sin() * la.cos()).atan2(d.cos() - la.sin() * la2.sin());
    (
        la2.to_degrees(),
        (lo2.to_degrees() + 180.0).rem_euclid(360.0) - 180.0,
    )
}

/// The point a fraction (0 to 1) of the way along the great circle from `a` to `b`.
pub fn along(a: (f64, f64), b: (f64, f64), fraction: f64) -> (f64, f64) {
    let delta = distance_km(a, b) / EARTH_RADIUS_KM;
    if delta < 1e-9 {
        return a;
    }
    let (la1, lo1) = (a.0.to_radians(), a.1.to_radians());
    let (la2, lo2) = (b.0.to_radians(), b.1.to_radians());
    let s = delta.sin();
    let wa = ((1.0 - fraction) * delta).sin() / s;
    let wb = (fraction * delta).sin() / s;
    let x = wa * la1.cos() * lo1.cos() + wb * la2.cos() * lo2.cos();
    let y = wa * la1.cos() * lo1.sin() + wb * la2.cos() * lo2.sin();
    let z = wa * la1.sin() + wb * la2.sin();
    (z.atan2(x.hypot(y)).to_degrees(), y.atan2(x).to_degrees())
}

/// A world map of one quantity, cell by cell: the value at the middle of each cell.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Grid {
    /// The latitude and longitude (degrees) of the middle of the south-west cell.
    pub lat0: f64,
    pub lon0: f64,
    /// The size of a cell (degrees).
    pub dlat: f64,
    pub dlon: f64,
    pub rows: usize,
    pub cols: usize,
    /// Row by row from the south, each row west to east: `rows × cols` values.
    pub values: Vec<f32>,
}

impl Grid {
    /// The world in cells of 2° of latitude by 4° of longitude (the size NOAA's D-RAP uses),
    /// each filled in by `value(lat, lon)`.
    pub fn world(value: impl FnMut(f64, f64) -> f64) -> Self {
        Self::fill(-89.0, -178.0, 2.0, 4.0, 90, 90, value)
    }

    pub fn fill(
        lat0: f64,
        lon0: f64,
        dlat: f64,
        dlon: f64,
        rows: usize,
        cols: usize,
        mut value: impl FnMut(f64, f64) -> f64,
    ) -> Self {
        let mut values = Vec::with_capacity(rows * cols);
        for r in 0..rows {
            let lat = lat0 + r as f64 * dlat;
            for c in 0..cols {
                let lon = lon0 + c as f64 * dlon;
                // One decimal is all anyone reads, and it keeps the JSON small.
                values.push(((value(lat, lon) * 10.0).round() / 10.0) as f32);
            }
        }
        Self {
            lat0,
            lon0,
            dlat,
            dlon,
            rows,
            cols,
            values,
        }
    }

    /// The value at a place, from the nearest cell.
    pub fn at(&self, lat: f64, lon: f64) -> Option<f32> {
        let r = ((lat - self.lat0) / self.dlat).round();
        let lon = (lon - self.lon0).rem_euclid(360.0);
        let c = (lon / self.dlon).round() as usize % self.cols.max(1);
        if r < 0.0 || r as usize >= self.rows {
            return None;
        }
        self.values.get(r as usize * self.cols + c).copied()
    }

    pub fn max(&self) -> f32 {
        self.values.iter().copied().fold(0.0, f32::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_and_points_along() {
        // Nelson to London, about 18,700 km.
        let d = distance_km((-41.27, 173.28), (51.5, -0.13));
        assert!((d - 18_700.0).abs() < 150.0, "{d}");
        let mid = along((0.0, 0.0), (0.0, 90.0), 0.5);
        assert!(mid.0.abs() < 1e-9 && (mid.1 - 45.0).abs() < 1e-9);
        assert_eq!(along((10.0, 20.0), (10.0, 20.0), 0.3), (10.0, 20.0));
        assert!((bearing((0.0, 0.0), (0.0, 10.0)) - 90.0).abs() < 1e-9);
        assert!((bearing((0.0, 0.0), (-10.0, 0.0)) - 180.0).abs() < 1e-9);
    }

    #[test]
    fn destinations_go_any_distance() {
        let nelson = (-41.27, 173.28);
        let london = (51.5, -0.13);
        let d = distance_km(nelson, london);
        let there = destination(nelson, bearing(nelson, london), d);
        assert!(distance_km(there, london) < 0.5, "{there:?}");
        // Half way round on any heading is the antipode.
        for heading in [0.0, 77.0, 200.0] {
            let a = destination(nelson, heading, std::f64::consts::PI * EARTH_RADIUS_KM);
            assert!(distance_km(a, (41.27, -6.72)) < 0.5, "{a:?}");
        }
    }

    #[test]
    fn grids_fill_and_look_up() {
        let g = Grid::world(|lat, lon| lat + lon / 1000.0);
        assert_eq!(g.values.len(), 8100);
        assert_eq!(g.at(-89.0, -178.0), Some(-89.2));
        assert_eq!(g.at(41.0, 174.0), Some(41.2));
        // Longitudes wrap.
        assert_eq!(g.at(41.0, 174.0 - 360.0), Some(41.2));
        assert_eq!(g.at(95.0, 0.0), None);
    }
}
