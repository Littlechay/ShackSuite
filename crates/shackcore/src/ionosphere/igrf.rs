//! The Earth's magnetic field from the IGRF coefficients (see `data/README.md`), for the two
//! things the propagation model needs from it: the dip (inclination), from which the CCIR
//! maps take their "modified dip latitude", and the field strength, which sets the electron
//! gyrofrequency.

use std::sync::OnceLock;

/// The field is evaluated to this degree: plenty for the dip at ionospheric heights.
const DEGREE: usize = 10;
/// The reference radius of the coefficients (km).
const A: f64 = 6371.2;
/// The epoch of the main-field coefficients.
const EPOCH: f64 = 2020.0;

struct Coefficients {
    /// g and h, indexed `[n][m]`, in nT, and their yearly change.
    g: [[f64; DEGREE + 1]; DEGREE + 1],
    h: [[f64; DEGREE + 1]; DEGREE + 1],
    dg: [[f64; DEGREE + 1]; DEGREE + 1],
    dh: [[f64; DEGREE + 1]; DEGREE + 1],
}

fn read(
    text: &str,
) -> (
    [[f64; DEGREE + 1]; DEGREE + 1],
    [[f64; DEGREE + 1]; DEGREE + 1],
) {
    let values: Vec<f64> = text
        .lines()
        .skip(2)
        .filter_map(|l| l.trim().parse().ok())
        .collect();
    let mut g = [[0.0; DEGREE + 1]; DEGREE + 1];
    let mut h = [[0.0; DEGREE + 1]; DEGREE + 1];
    let mut i = 0;
    'all: for n in 1..=13 {
        for m in 0..=n {
            for is_h in [false, true] {
                if is_h && m == 0 {
                    continue;
                }
                let Some(&v) = values.get(i) else { break 'all };
                i += 1;
                if n <= DEGREE {
                    if is_h {
                        h[n][m] = v;
                    } else {
                        g[n][m] = v;
                    }
                }
            }
        }
    }
    (g, h)
}

fn coefficients() -> &'static Coefficients {
    static C: OnceLock<Coefficients> = OnceLock::new();
    C.get_or_init(|| {
        let (g, h) = read(include_str!("../../data/igrf/igrf2020.dat"));
        let (dg, dh) = read(include_str!("../../data/igrf/igrf2020s.dat"));
        Coefficients { g, h, dg, dh }
    })
}

/// The field at a place: north, east and down components (nT).
#[derive(Debug, Clone, Copy)]
pub struct Field {
    pub north: f64,
    pub east: f64,
    pub down: f64,
}

impl Field {
    /// Total strength (nT).
    pub fn total(&self) -> f64 {
        (self.north * self.north + self.east * self.east + self.down * self.down).sqrt()
    }

    /// Dip (inclination), degrees: positive where the field points down (the northern
    /// hemisphere, mostly).
    pub fn dip(&self) -> f64 {
        self.down.atan2(self.north.hypot(self.east)).to_degrees()
    }

    /// The electron gyrofrequency (MHz): 0.028 MHz per µT.
    pub fn gyro_mhz(&self) -> f64 {
        2.8e-5 * self.total()
    }
}

/// The field at a latitude and longitude (degrees), a height above the surface (km) and a
/// decimal year. The Earth is taken as a sphere, which is close enough for the dip.
pub fn field(lat: f64, lon: f64, height_km: f64, year: f64) -> Field {
    let c = coefficients();
    let t = year - EPOCH;
    let theta = (90.0 - lat.clamp(-89.999, 89.999)).to_radians();
    let (st, ct) = theta.sin_cos();
    let phi = lon.to_radians();
    let ratio = A / (A + height_km);

    // Schmidt semi-normalised associated Legendre functions and their θ derivatives, built
    // from Gauss-normalised ones with the usual recursion.
    let mut p = [[0.0; DEGREE + 1]; DEGREE + 1];
    let mut dp = [[0.0; DEGREE + 1]; DEGREE + 1];
    let mut schmidt = [[0.0; DEGREE + 1]; DEGREE + 1];
    p[0][0] = 1.0;
    schmidt[0][0] = 1.0;
    for n in 1..=DEGREE {
        schmidt[n][0] = schmidt[n - 1][0] * (2 * n - 1) as f64 / n as f64;
        for m in 1..=n {
            let delta = if m == 1 { 2.0 } else { 1.0 };
            schmidt[n][m] =
                schmidt[n][m - 1] * (((n - m + 1) as f64 * delta) / (n + m) as f64).sqrt();
        }
        for m in 0..=n {
            if n == m {
                p[n][m] = st * p[n - 1][m - 1];
                dp[n][m] = st * dp[n - 1][m - 1] + ct * p[n - 1][m - 1];
            } else if n == 1 {
                p[n][m] = ct;
                dp[n][m] = -st;
            } else {
                let k = if m <= n - 2 {
                    (((n - 1) * (n - 1)) as f64 - (m * m) as f64)
                        / (((2 * n - 1) * (2 * n - 3)) as f64)
                } else {
                    0.0
                };
                p[n][m] = ct * p[n - 1][m] - k * p[n - 2][m];
                dp[n][m] = ct * dp[n - 1][m] - st * p[n - 1][m] - k * dp[n - 2][m];
            }
        }
    }

    let (mut br, mut bt, mut bp) = (0.0, 0.0, 0.0);
    let mut rn = ratio * ratio; // (a/r)^(n+2), starting at n = 0
    for n in 1..=DEGREE {
        rn *= ratio;
        for m in 0..=n {
            let g = (c.g[n][m] + c.dg[n][m] * t) * schmidt[n][m];
            let h = (c.h[n][m] + c.dh[n][m] * t) * schmidt[n][m];
            let (sm, cm) = (m as f64 * phi).sin_cos();
            let a = g * cm + h * sm;
            br += (n + 1) as f64 * rn * a * p[n][m];
            bt -= rn * a * dp[n][m];
            bp += rn * m as f64 * (g * sm - h * cm) * p[n][m];
        }
    }
    let bp = if st.abs() > 1e-9 { bp / st } else { 0.0 };
    Field {
        north: -bt,
        east: bp,
        down: -br,
    }
}

/// The modified dip latitude ("modip") the CCIR maps are drawn against, degrees: from the
/// dip I and latitude φ, tan(modip) = I / √cos φ. Rawer's coordinate follows the dip near
/// the magnetic equator and the latitude towards the poles.
pub fn modip(lat: f64, lon: f64, year: f64) -> f64 {
    modip_from_dip(field(lat, lon, 300.0, year).dip(), lat)
}

/// The modified dip latitude from a dip and latitude already known (degrees).
pub fn modip_from_dip(dip: f64, lat: f64) -> f64 {
    let c = lat.to_radians().cos().max(1e-6);
    (dip.to_radians() / c.sqrt()).atan().to_degrees()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dip_and_strength_at_known_places() {
        // At the surface, around 2026 (from NOAA's calculator, rounded).
        // London: dip about 66°, total about 48,900 nT.
        let london = field(51.5, -0.1, 0.0, 2026.0);
        assert!((london.dip() - 66.4).abs() < 1.5, "{}", london.dip());
        assert!(
            (london.total() - 48_900.0).abs() < 1_500.0,
            "{}",
            london.total()
        );
        // Nelson: dip about −66°, total about 56,000 nT.
        let nelson = field(-41.3, 173.3, 0.0, 2026.0);
        assert!((nelson.dip() + 66.0).abs() < 2.0, "{}", nelson.dip());
        assert!(
            (nelson.total() - 56_000.0).abs() < 2_000.0,
            "{}",
            nelson.total()
        );
        // The South Atlantic anomaly is weak.
        assert!(field(-25.0, -50.0, 0.0, 2026.0).total() < 25_000.0);
    }

    #[test]
    fn modip_follows_the_magnetic_equator() {
        // The Jicamarca observatory in Peru was built on the dip equator; it crosses southern
        // India too.
        assert!(modip(-11.95, -76.87, 2026.0).abs() < 4.0);
        assert!(modip(7.0, 77.0, 2026.0).abs() < 4.0);
        assert!(modip(60.0, 10.0, 2026.0) > 55.0);
        assert!(modip(-60.0, 170.0, 2026.0) < -55.0);
    }
}
