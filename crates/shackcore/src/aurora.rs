//! The aurora forecast from NOAA SWPC's OVATION model (public domain): for every degree of
//! latitude and longitude, the chance (0 to 100 %) of seeing aurora overhead in the next
//! half hour or so. The server fetches `/json/ovation_aurora_latest.json` every ten minutes;
//! this module reads it, without any network.
//!
//! The file is a 360 × 181 grid, about 900 kB, nearly all of it zero. Only the cells at or
//! above [`MIN_CHANCE`] are kept, which is a few thousand at most.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;

/// Cells with a lower chance than this (per cent) are left out: too faint to matter.
pub const MIN_CHANCE: u8 = 3;

/// The forecast as last fetched.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AuroraMap {
    /// When the model's input was observed (UTC, ISO 8601), as SWPC gives it.
    pub observed: Option<String>,
    /// The time the forecast is for (UTC, ISO 8601).
    pub forecast: Option<String>,
    /// Each one-degree cell with a chance of at least [`MIN_CHANCE`] %, as
    /// `[longitude, latitude, chance]`: longitude −180 to 179 and latitude −90 to 90 (the
    /// middle of the cell, in whole degrees), chance 0 to 100.
    #[schema(value_type = Vec<Vec<i32>>)]
    pub cells: Vec<[i16; 3]>,
    /// The highest chance anywhere, north and south, for the key.
    pub north_max: u8,
    pub south_max: u8,
    /// When the server last fetched it (UTC), and why the last fetch failed, if it did.
    pub fetched_at: Option<String>,
    pub error: Option<String>,
}

fn whole(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f.round() as i64)),
        Value::String(s) => s.trim().parse::<f64>().ok().map(|f| f.round() as i64),
        _ => None,
    }
}

/// Reads SWPC's OVATION file. Keeps the `fetched_at` and `error` fields empty.
pub fn parse_ovation(json: &str) -> Result<AuroraMap, String> {
    let root: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let text = |key: &str| root.get(key).and_then(Value::as_str).map(str::to_owned);
    let rows = root
        .get("coordinates")
        .and_then(Value::as_array)
        .ok_or("no coordinates in the aurora file")?;
    let mut map = AuroraMap {
        observed: text("Observation Time"),
        forecast: text("Forecast Time"),
        ..AuroraMap::default()
    };
    for row in rows {
        let Some([lon, lat, chance]) = row
            .as_array()
            .and_then(|r| Some([whole(r.first()?)?, whole(r.get(1)?)?, whole(r.get(2)?)?]))
        else {
            continue;
        };
        if !(-90..=90).contains(&lat) || !(-360..=360).contains(&lon) {
            continue;
        }
        let chance = chance.clamp(0, 100) as u8;
        if chance < MIN_CHANCE {
            continue;
        }
        // SWPC gives 0 to 359; the map works in −180 to 179.
        let lon = (lon + 180).rem_euclid(360) - 180;
        if lat >= 0 {
            map.north_max = map.north_max.max(chance);
        } else {
            map.south_max = map.south_max.max(chance);
        }
        map.cells.push([lon as i16, lat as i16, i16::from(chance)]);
    }
    if rows.is_empty() {
        return Err("the aurora file has no cells".into());
    }
    // Rows of latitude, west to east, so the map can join neighbours into strips.
    map.cells.sort_by_key(|c| (c[1], c[0]));
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_cells_worth_drawing_in_map_longitudes() {
        let json = r#"{
            "Observation Time": "2026-12-04T19:42:00Z",
            "Forecast Time": "2026-12-04T20:31:00Z",
            "Data Format": "[Longitude, Latitude, Aurora]",
            "coordinates": [[0, -90, 13], [0, -89, 0], [0, 65, 2], [10, 66, 40],
                            [200, 67, 85], [359, 66, 7], [180, -70, 25]]
        }"#;
        let map = parse_ovation(json).unwrap();
        assert_eq!(map.observed.as_deref(), Some("2026-12-04T19:42:00Z"));
        assert_eq!(map.forecast.as_deref(), Some("2026-12-04T20:31:00Z"));
        assert_eq!(
            map.cells,
            vec![
                [0, -90, 13],
                [-180, -70, 25],
                [-1, 66, 7],
                [10, 66, 40],
                [-160, 67, 85]
            ]
        );
        assert_eq!((map.north_max, map.south_max), (85, 25));
    }

    #[test]
    fn says_what_is_wrong_with_a_bad_file() {
        assert!(parse_ovation("[]").unwrap_err().contains("coordinates"));
        assert!(parse_ovation(r#"{"coordinates": []}"#).is_err());
        assert!(parse_ovation("not json").is_err());
    }
}
