//! Where stations are: positions from Maidenhead locators or from DXCC entity data.
//!
//! Latitudes are degrees north and longitudes degrees east (south and west negative), as in
//! the rest of the suite.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::dxcc::Entity;

/// How a position was found, which says how far it can be trusted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PositionSource {
    /// The centre of the station's Maidenhead locator: within about 100 km for four
    /// characters, 5 km for six.
    Grid,
    /// The middle of the station's DXCC entity, from the Country Files data. Only a rough
    /// guide, for large countries thousands of kilometres from the station.
    Dxcc,
    /// The locator in the station's callbook entry (QRZ.com): where it lives, which is where
    /// it usually operates from, as precise as any locator.
    Callbook,
}

/// Where a station is.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Position {
    /// Degrees north (south negative).
    pub lat: f64,
    /// Degrees east (west negative).
    pub lon: f64,
    pub source: PositionSource,
}

impl Position {
    /// The centre of a locator, or `None` if the text isn't one.
    pub fn from_grid(locator: &str) -> Option<Self> {
        locator_centre(locator).map(|(lat, lon)| Self {
            lat,
            lon,
            source: PositionSource::Grid,
        })
    }

    /// The middle of a DXCC entity.
    pub fn from_entity(entity: &Entity) -> Self {
        Self {
            lat: entity.lat,
            lon: entity.lon,
            source: PositionSource::Dxcc,
        }
    }

    /// The best position available: the locator if it is valid, otherwise the entity.
    /// A callbook entry's locator, if it is one.
    pub fn from_callbook(locator: &str) -> Option<Self> {
        Self::from_grid(locator).map(|p| Self {
            source: PositionSource::Callbook,
            ..p
        })
    }

    pub fn best(grid: Option<&str>, entity: Option<&Entity>) -> Option<Self> {
        grid.and_then(Self::from_grid)
            .or_else(|| entity.map(Self::from_entity))
    }
}

/// The centre `(lat, lon)` of a Maidenhead locator of 2, 4, 6 or 8 characters (any letter
/// case), or `None` if the text isn't one.
pub fn locator_centre(locator: &str) -> Option<(f64, f64)> {
    let b = locator.trim().as_bytes();
    if !matches!(b.len(), 2 | 4 | 6 | 8) {
        return None;
    }
    let upper = |i: usize| b[i].to_ascii_uppercase();
    let in_range = |i: usize| -> bool {
        match i {
            0 | 1 => (b'A'..=b'R').contains(&upper(i)),
            2 | 3 | 6 | 7 => b[i].is_ascii_digit(),
            _ => (b'A'..=b'X').contains(&upper(i)),
        }
    };
    if !(0..b.len()).all(in_range) {
        return None;
    }
    let mut west = f64::from(upper(0) - b'A') * 20.0 - 180.0;
    let mut south = f64::from(upper(1) - b'A') * 10.0 - 90.0;
    let (mut width, mut height) = (20.0, 10.0);
    if b.len() >= 4 {
        (width, height) = (2.0, 1.0);
        west += f64::from(b[2] - b'0') * width;
        south += f64::from(b[3] - b'0') * height;
    }
    if b.len() >= 6 {
        (width, height) = (width / 24.0, height / 24.0);
        west += f64::from(upper(4) - b'A') * width;
        south += f64::from(upper(5) - b'A') * height;
    }
    if b.len() >= 8 {
        (width, height) = (width / 10.0, height / 10.0);
        west += f64::from(b[6] - b'0') * width;
        south += f64::from(b[7] - b'0') * height;
    }
    Some((south + height / 2.0, west + width / 2.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: (f64, f64), b: (f64, f64)) -> bool {
        (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9
    }

    #[test]
    fn locators_give_the_centre_of_their_cell() {
        assert!(close(locator_centre("JJ").unwrap(), (5.0, 10.0)));
        assert!(close(locator_centre("IO91").unwrap(), (51.5, -1.0)));
        assert!(close(locator_centre("RE68").unwrap(), (-41.5, 173.0)));
        assert!(close(
            locator_centre("re68HR").unwrap(),
            (-42.0 + 17.5 / 24.0, 172.0 + 7.5 / 12.0)
        ));
        assert!(close(
            locator_centre("FN31pr21").unwrap(),
            (
                41.0 + 17.0 / 24.0 + 1.5 / 240.0,
                -74.0 + 15.0 / 12.0 + 2.5 / 120.0
            )
        ));
    }

    #[test]
    fn non_locators_are_refused() {
        for bad in [
            "",
            "R",
            "RE6",
            "SE68",
            "RE68yz",
            "RE68hr1",
            "RE68hr12ab",
            "R?68",
        ] {
            assert_eq!(locator_centre(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_locator_beats_the_entity() {
        let entity = Entity {
            name: "New Zealand".into(),
            prefix: "ZL".into(),
            adif: Some(170),
            continent: "OC".into(),
            cq_zone: 32,
            itu_zone: 60,
            lat: -41.83,
            lon: 174.78,
            dxcc: true,
        };
        let p = Position::best(Some("RE68"), Some(&entity)).unwrap();
        assert_eq!(p.source, PositionSource::Grid);
        let p = Position::best(Some("nonsense"), Some(&entity)).unwrap();
        assert_eq!(p.source, PositionSource::Dxcc);
        assert_eq!((p.lat, p.lon), (-41.83, 174.78));
        assert_eq!(Position::best(None, None), None);
    }

    #[test]
    fn positions_serialise_with_a_lower_case_source() {
        let json = serde_json::to_string(&Position::from_grid("JJ00").unwrap()).unwrap();
        assert_eq!(json, r#"{"lat":0.5,"lon":1.0,"source":"grid"}"#);
    }
}
