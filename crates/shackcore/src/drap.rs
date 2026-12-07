//! NOAA SWPC's D-Region Absorption Prediction (D-RAP, public domain): for every 2° of
//! latitude and 4° of longitude, the highest frequency that loses 1 dB to absorption in the
//! D layer. Normally only a few MHz by day; a solar flare raises it over the sunlit side,
//! and a proton event over the poles, which is what HF fade-outs and polar cap absorption
//! look like. The server fetches `/text/drap_global_frequencies.txt`; this module reads it.
//!
//! The file has `#` comment lines (the time, the X-ray and proton status, the expected
//! recovery), a line of longitudes, a line of dashes, and a row for each latitude from the
//! north: `  89 |   0.0   0.0 …`.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::ionosphere::Grid;

/// The absorption map as last fetched.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct DrapMap {
    /// The time the map is for, as SWPC gives it ("2026-12-07 01:23 UTC").
    pub valid_at: Option<String>,
    /// SWPC's words on the X-ray and proton levels, and how long until things recover.
    pub xray: Option<String>,
    pub proton: Option<String>,
    pub recovery: Option<String>,
    /// The highest frequency affected by 1 dB of absorption (MHz), cell by cell.
    pub grid: Option<Grid>,
    /// The highest value anywhere (MHz).
    pub max: f32,
    /// When the server last fetched it (UTC), and why the last fetch failed, if it did.
    pub fetched_at: Option<String>,
    pub error: Option<String>,
}

fn after<'a>(line: &'a str, label: &str) -> Option<&'a str> {
    let rest = line.trim_start_matches('#').trim_start();
    let rest = rest.strip_prefix(label)?;
    let value = rest.trim_start().trim_start_matches(':').trim();
    (!value.is_empty()).then_some(value)
}

/// Reads SWPC's text file. Keeps `fetched_at` and `error` empty.
pub fn parse_drap(text: &str) -> Result<DrapMap, String> {
    let mut map = DrapMap::default();
    let mut lons: Vec<f64> = Vec::new();
    // Rows as (latitude, values), north first as the file has them.
    let mut rows: Vec<(f64, Vec<f32>)> = Vec::new();
    for line in text.lines() {
        let line = line.trim_end();
        if line.trim_start().starts_with('#') {
            if let Some(v) = after(line, "Product Valid At") {
                map.valid_at = Some(v.to_owned());
            } else if let Some(v) = after(line, "Estimated Recovery Time") {
                map.recovery = Some(v.to_owned());
            } else if let Some(v) = after(line, "X-RAY Message") {
                map.xray = Some(v.to_owned());
            } else if let Some(v) = after(line, "Proton Message") {
                map.proton = Some(v.to_owned());
            }
            continue;
        }
        if let Some((lat, values)) = line.split_once('|') {
            let Ok(lat) = lat.trim().parse::<f64>() else {
                continue;
            };
            let values: Vec<f32> = values
                .split_whitespace()
                .filter_map(|v| v.parse().ok())
                .collect();
            rows.push((lat, values));
        } else if lons.is_empty() {
            let numbers: Vec<f64> = line
                .split_whitespace()
                .filter_map(|v| v.parse().ok())
                .collect();
            if numbers.len() >= 2 && numbers.len() == line.split_whitespace().count() {
                lons = numbers;
            }
        }
    }
    if lons.len() < 2 || rows.len() < 2 {
        return Err("the D-RAP file has no grid".into());
    }
    let cols = lons.len();
    if rows.iter().any(|(_, v)| v.len() != cols) {
        return Err("the D-RAP file has rows of different lengths".into());
    }
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (lat0, dlat) = (rows[0].0, rows[1].0 - rows[0].0);
    let (lon0, dlon) = (lons[0], lons[1] - lons[0]);
    let values: Vec<f32> = rows.iter().flat_map(|(_, v)| v.iter().copied()).collect();
    map.max = values.iter().copied().fold(0.0, f32::max);
    map.grid = Some(Grid {
        lat0,
        lon0,
        dlat,
        dlon,
        rows: rows.len(),
        cols,
        values,
    });
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_header_and_grid() {
        let text = "\
# Product: D-Region Absorption         /images/drap2_tab.txt
# Product Valid At : 2026-12-07 01:23 UTC
# Estimated Recovery Time : No Estimate
#  X-RAY Message : Normal X-ray Background
#  Proton Message : Normal Proton Background
# Frequency (MHz) as a function of Latitude and Longitude
       -178  -174  -170
     ------------------
  3 |   0.0   1.5   0.0
  1 |   2.0   4.5   3.1
 -1 |   0.0   0.0   0.2
";
        let map = parse_drap(text).unwrap();
        assert_eq!(map.valid_at.as_deref(), Some("2026-12-07 01:23 UTC"));
        assert_eq!(map.recovery.as_deref(), Some("No Estimate"));
        assert_eq!(map.xray.as_deref(), Some("Normal X-ray Background"));
        assert_eq!(map.proton.as_deref(), Some("Normal Proton Background"));
        assert_eq!(map.max, 4.5);
        let grid = map.grid.unwrap();
        assert_eq!((grid.rows, grid.cols), (3, 3));
        assert_eq!(
            (grid.lat0, grid.dlat, grid.lon0, grid.dlon),
            (-1.0, 2.0, -178.0, 4.0)
        );
        // South first.
        assert_eq!(
            grid.values,
            vec![0.0, 0.0, 0.2, 2.0, 4.5, 3.1, 0.0, 1.5, 0.0]
        );
        assert_eq!(grid.at(1.0, -174.0), Some(4.5));
    }

    #[test]
    fn says_what_is_wrong() {
        assert!(parse_drap("").is_err());
        assert!(
            parse_drap(" -178 -174 -170 -166 -162 -158 -154 -150 -146 -142\n  1 | 0.0\n -1 | 0.0")
                .is_err()
        );
    }
}
