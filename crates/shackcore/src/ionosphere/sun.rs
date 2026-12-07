//! Where the sun is: the point it is overhead, and its zenith angle anywhere, from NOAA's
//! low-precision formulas (good to a small fraction of a degree, far better than the model
//! needs).

/// Days since 2000-01-01 12:00 UTC from a Unix time (seconds).
fn days_j2000(unix: i64) -> f64 {
    (unix as f64 - 946_728_000.0) / 86_400.0
}

/// The latitude and longitude (degrees) where the sun is overhead at a Unix time.
pub fn subsolar(unix: i64) -> (f64, f64) {
    let d = days_j2000(unix);
    let g = (357.529 + 0.985_600_28 * d).to_radians();
    let q = 280.459 + 0.985_647_36 * d;
    let l = (q + 1.915 * g.sin() + 0.020 * (2.0 * g).sin()).to_radians();
    let e = (23.439 - 0.000_000_36 * d).to_radians();
    let ra = (e.cos() * l.sin()).atan2(l.cos()).to_degrees();
    let dec = (e.sin() * l.sin()).asin().to_degrees();
    // Greenwich mean sidereal time, degrees.
    let gmst = (280.460_618_37 + 360.985_647_366_29 * d).rem_euclid(360.0);
    let lon = (ra - gmst + 540.0).rem_euclid(360.0) - 180.0;
    (dec, lon)
}

/// The sun's zenith angle (degrees, 0 overhead, 90 on the horizon) at a place, given the
/// subsolar point.
pub fn zenith(lat: f64, lon: f64, sub: (f64, f64)) -> f64 {
    let (la, sa) = (lat.to_radians(), sub.0.to_radians());
    let dl = (lon - sub.1).to_radians();
    (la.sin() * sa.sin() + la.cos() * sa.cos() * dl.cos())
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solstice_noon_over_greenwich() {
        // 2026-06-21 12:00 UTC: the sun over the Tropic of Cancer, near 0° longitude (the
        // equation of time moves it a little).
        let (lat, lon) = subsolar(1_782_043_200);
        assert!((lat - 23.44).abs() < 0.1, "{lat}");
        assert!(lon.abs() < 1.0, "{lon}");
        assert!(zenith(23.44, 0.0, (lat, lon)) < 1.0);
        assert!((zenith(-66.56, 0.0, (lat, lon)) - 90.0).abs() < 1.0);
    }
}
