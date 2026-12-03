//! Station settings: who and where the shack is.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::validate::{self, Checker, Strictness};

/// Station settings as submitted by a client.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StationSettingsInput {
    /// The station's callsign. Required.
    pub callsign: String,
    /// Maidenhead grid square.
    #[serde(default)]
    pub grid_square: Option<String>,
    /// Town or locality.
    #[serde(default)]
    pub qth: Option<String>,
    /// Country.
    #[serde(default)]
    pub country: Option<String>,
    /// DXCC entity number.
    #[serde(default)]
    pub dxcc: Option<i64>,
    /// Time zone name, e.g. `Europe/London`.
    #[serde(default)]
    pub timezone: Option<String>,
    /// A name for the station, e.g. a club name.
    #[serde(default)]
    pub station_name: Option<String>,
}

impl StationSettingsInput {
    /// Parses JSON, rejecting unknown fields.
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        serde_json::from_slice(bytes).map_err(|e| e.to_string())
    }

    /// Validates and normalises the settings in place, returning every problem found.
    pub fn normalise(&mut self) -> Result<(), Vec<String>> {
        let mut c = Checker::new(Strictness::Strict);
        let mut callsign = Some(std::mem::take(&mut self.callsign));
        c.required_str("callsign", &mut callsign, validate::callsign);
        self.callsign = callsign.unwrap_or_default();
        c.opt_str("grid_square", &mut self.grid_square, validate::grid);
        c.opt_str("qth", &mut self.qth, validate::text);
        c.opt_str("country", &mut self.country, validate::text);
        c.opt_i64("dxcc", &mut self.dxcc, validate::dxcc);
        c.opt_str("timezone", &mut self.timezone, validate::text);
        c.opt_str("station_name", &mut self.station_name, validate::text);
        c.finish().map(|_| ())
    }
}

/// The stored station settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct StationSettings {
    /// The station's callsign.
    pub callsign: String,
    /// Maidenhead grid square.
    pub grid_square: Option<String>,
    /// Town or locality.
    pub qth: Option<String>,
    /// Country.
    pub country: Option<String>,
    /// DXCC entity number.
    pub dxcc: Option<i64>,
    /// Time zone name.
    pub timezone: Option<String>,
    /// A name for the station.
    pub station_name: Option<String>,
    /// When the settings last changed, `YYYY-MM-DDTHH:MM:SS.sssZ`.
    pub updated_at: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_normalised() {
        let mut s = StationSettingsInput::from_json(
            br#"{"callsign":"g4abc","grid_square":"io91wm","dxcc":223}"#,
        )
        .unwrap();
        s.normalise().unwrap();
        assert_eq!(s.callsign, "G4ABC");
        assert_eq!(s.grid_square.as_deref(), Some("IO91wm"));
    }

    #[test]
    fn bad_settings_report_every_problem() {
        let mut s =
            StationSettingsInput::from_json(br#"{"callsign":"","grid_square":"zz","dxcc":5000}"#)
                .unwrap();
        assert_eq!(s.normalise().unwrap_err().len(), 3);
    }

    #[test]
    fn unknown_fields_and_missing_callsign_are_rejected() {
        assert!(StationSettingsInput::from_json(br#"{"callsign":"G4ABC","x":1}"#).is_err());
        assert!(StationSettingsInput::from_json(br#"{"qth":"Leeds"}"#).is_err());
    }
}
