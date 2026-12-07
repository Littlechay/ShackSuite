//! Sun and geomagnetic indices from NOAA's Space Weather Prediction Center (SWPC), whose
//! data is public domain. The server fetches four small JSON files every 15 minutes; this
//! module reads them, without any network.
//!
//! - `/json/f107_cm_flux.json`: the 10.7 cm solar flux (SFI), newest first.
//! - `/json/solar-cycle/swpc_observed_ssn.json`: the daily sunspot number.
//! - `/products/noaa-planetary-k-index.json`: the 3-hourly planetary K index and its ap.
//! - `/json/goes/primary/xrays-6-hour.json`: GOES X-ray flux by the minute.
//! - `/json/solar-cycle/predicted-solar-cycle.json`: the predicted 12-month smoothed
//!   sunspot number, month by month, which the propagation model works from.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;

/// The indices as last fetched. Each is `None` until its file has been read.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct SolarIndices {
    /// Solar flux index, 10.7 cm (2800 MHz), in solar flux units.
    pub sfi: Option<f64>,
    /// When the flux was measured (UTC, ISO 8601).
    pub sfi_time: Option<String>,
    /// Sunspot number for the latest day reported.
    pub ssn: Option<u32>,
    pub ssn_date: Option<String>,
    /// Planetary K index of the latest 3-hour period (0 to 9).
    pub k: Option<f64>,
    pub k_time: Option<String>,
    /// Planetary A index: the mean of the last eight 3-hourly ap values (24 hours).
    pub a: Option<u32>,
    /// The latest X-ray flux as a flare class (`B5.5`, `C1.2`, `M2.0`).
    pub xray: Option<String>,
    pub xray_time: Option<String>,
    /// The predicted 12-month smoothed sunspot number, month by month from the current one.
    #[serde(default)]
    pub smoothed_ssn: Vec<SmoothedSsn>,
    /// When the server last fetched them (UTC), and why the last fetch failed, if it did.
    pub fetched_at: Option<String>,
    pub error: Option<String>,
}

/// A month's predicted smoothed sunspot number.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct SmoothedSsn {
    /// `2026-12`.
    pub month: String,
    pub ssn: f64,
}

impl SolarIndices {
    /// The sunspot number the propagation model should use for a month (`2026-12`): the
    /// predicted smoothed number; failing that, the nearest month predicted; failing that,
    /// one worked out from today's numbers.
    pub fn r12_for(&self, month: &str) -> f64 {
        if let Some(m) = self.smoothed_ssn.iter().find(|m| m.month == month) {
            return m.ssn;
        }
        // The table is sorted by month: before it, its first month; after it, its last.
        let nearest = if self
            .smoothed_ssn
            .first()
            .is_some_and(|m| month < m.month.as_str())
        {
            self.smoothed_ssn.first()
        } else {
            self.smoothed_ssn.last()
        };
        if let Some(m) = nearest {
            return m.ssn;
        }
        if let Some(sfi) = self.sfi {
            // The inverse of the usual flux–sunspot relation.
            return ((sfi - 63.7) / 0.728).clamp(0.0, 250.0);
        }
        self.ssn.map_or(70.0, f64::from)
    }
}

/// The predicted smoothed sunspot numbers, oldest month first.
pub fn parse_predicted_cycle(json: &str) -> Result<Vec<SmoothedSsn>, String> {
    let list: Vec<Value> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let mut months: Vec<SmoothedSsn> = list
        .iter()
        .filter_map(|e| {
            Some(SmoothedSsn {
                month: text(e, "time-tag")?.get(..7)?.to_owned(),
                ssn: e.get("predicted_ssn").and_then(number)?,
            })
        })
        .collect();
    months.sort_by(|a, b| a.month.cmp(&b.month));
    if months.is_empty() {
        return Err("no predicted sunspot numbers in the file".into());
    }
    Ok(months)
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// The newest solar flux: the entry with the latest `time_tag` and a flux.
pub fn parse_flux(json: &str) -> Result<(f64, String), String> {
    let list: Vec<Value> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    list.iter()
        .filter_map(|e| Some((e.get("flux").and_then(number)?, text(e, "time_tag")?)))
        .max_by(|a, b| a.1.cmp(&b.1))
        .ok_or_else(|| "no flux in the file".into())
}

/// The latest daily sunspot number.
pub fn parse_ssn(json: &str) -> Result<(u32, String), String> {
    let list: Vec<Value> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    list.iter()
        .filter_map(|e| {
            let n = e.get("swpc_ssn").and_then(number)?;
            Some((n.max(0.0).round() as u32, text(e, "Obsdate")?))
        })
        .max_by(|a, b| a.1.cmp(&b.1))
        .map(|(n, d)| (n, d.get(..10).unwrap_or(&d).to_owned()))
        .ok_or_else(|| "no sunspot number in the file".into())
}

/// The latest K index with its time, and the A index from the last eight ap values. Takes
/// either form SWPC has used: objects (`{"time_tag", "Kp", "a_running"}`) or rows of text
/// after a header row (`["time_tag", "Kp", "a_running", "station_count"]`).
pub fn parse_kp(json: &str) -> Result<(f64, String, Option<u32>), String> {
    let list: Vec<Value> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let mut rows: Vec<(String, f64, Option<f64>)> = list
        .iter()
        .filter_map(|e| match e {
            Value::Object(_) => Some((
                text(e, "time_tag")?,
                e.get("Kp").and_then(number)?,
                e.get("a_running").and_then(number),
            )),
            Value::Array(cells) => Some((
                cells.first()?.as_str()?.to_owned(),
                number(cells.get(1)?)?,
                cells.get(2).and_then(number),
            )),
            _ => None,
        })
        .collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    let (time, k, _) = rows.last().cloned().ok_or("no K index in the file")?;
    let ap: Vec<f64> = rows.iter().rev().take(8).filter_map(|r| r.2).collect();
    let a = (!ap.is_empty()).then(|| (ap.iter().sum::<f64>() / ap.len() as f64).round() as u32);
    Ok((k, time, a))
}

/// An X-ray flux (W/m², 0.1–0.8 nm) as a flare class: A, B, C, M or X and a figure.
pub fn xray_class(flux: f64) -> String {
    let (letter, base) = if flux >= 1e-4 {
        ('X', 1e-4)
    } else if flux >= 1e-5 {
        ('M', 1e-5)
    } else if flux >= 1e-6 {
        ('C', 1e-6)
    } else if flux >= 1e-7 {
        ('B', 1e-7)
    } else {
        ('A', 1e-8)
    };
    format!("{letter}{:.1}", flux / base)
}

/// The latest long-wave (0.1–0.8 nm) X-ray reading, as a class, with its time.
pub fn parse_xray(json: &str) -> Result<(String, String), String> {
    let list: Vec<Value> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    list.iter()
        .filter(|e| e.get("energy").and_then(Value::as_str) == Some("0.1-0.8nm"))
        .filter_map(|e| Some((e.get("flux").and_then(number)?, text(e, "time_tag")?)))
        .filter(|(f, _)| *f > 0.0)
        .max_by(|a, b| a.1.cmp(&b.1))
        .map(|(f, t)| (xray_class(f), t))
        .ok_or_else(|| "no X-ray reading in the file".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn predicted_cycle_and_the_r12_used() {
        let json = r#"[{"time-tag":"2026-12","predicted_ssn":80.9,"high_ssn":90.9},
                       {"time-tag":"2026-11","predicted_ssn":81.5},
                       {"time-tag":"2027-01","predicted_ssn":79.8}]"#;
        let months = parse_predicted_cycle(json).unwrap();
        assert_eq!(months.len(), 3);
        assert_eq!(months[0].month, "2026-11");
        let s = SolarIndices {
            smoothed_ssn: months,
            ..Default::default()
        };
        assert_eq!(s.r12_for("2026-12"), 80.9);
        // Outside the table, the nearest end of it.
        assert_eq!(s.r12_for("2031-05"), 79.8);
        assert_eq!(s.r12_for("2020-01"), 81.5);
        let flux_only = SolarIndices {
            sfi: Some(136.5),
            ..Default::default()
        };
        assert!((flux_only.r12_for("2026-12") - 100.0).abs() < 0.1);
        assert_eq!(SolarIndices::default().r12_for("2026-12"), 70.0);
        assert!(parse_predicted_cycle("[]").is_err());
    }

    #[test]
    fn flux_newest_entry() {
        let json = r#"[
            {"time_tag":"2026-12-03T22:00:00","frequency":2800,"flux":118.0,"reporting_schedule":"Afternoon"},
            {"time_tag":"2026-12-03T20:00:00","frequency":2800,"flux":127.0,"reporting_schedule":"Noon"}
        ]"#;
        assert_eq!(
            parse_flux(json).unwrap(),
            (118.0, "2026-12-03T22:00:00".into())
        );
        assert!(parse_flux("[]").is_err());
    }

    #[test]
    fn sunspots_latest_day() {
        let json = r#"[{"Obsdate":"2026-12-02T00:00:00","swpc_ssn":101},
                       {"Obsdate":"1996-03-12T00:00:00","swpc_ssn":0},
                       {"Obsdate":"2026-12-03T00:00:00","swpc_ssn":96}]"#;
        assert_eq!(parse_ssn(json).unwrap(), (96, "2026-12-03".into()));
    }

    #[test]
    fn k_and_a_in_both_forms() {
        let objects = r#"[
            {"time_tag":"2026-12-03T00:00:00","Kp":2.00,"a_running":7,"station_count":8},
            {"time_tag":"2026-12-03T03:00:00","Kp":1.00,"a_running":4,"station_count":8},
            {"time_tag":"2026-12-04T00:00:00","Kp":2.33,"a_running":9,"station_count":8}
        ]"#;
        let (k, time, a) = parse_kp(objects).unwrap();
        assert_eq!(k, 2.33);
        assert_eq!(time, "2026-12-04T00:00:00");
        assert_eq!(a, Some(7)); // (7 + 4 + 9) / 3
        let rows = r#"[["time_tag","Kp","a_running","station_count"],
                       ["2026-12-04 00:00:00.000","2.33","9","8"],
                       ["2026-12-04 03:00:00.000","3.00","15","8"]]"#;
        let (k, _, a) = parse_kp(rows).unwrap();
        assert_eq!(k, 3.0);
        assert_eq!(a, Some(12));
    }

    #[test]
    fn xray_classes() {
        assert_eq!(xray_class(5.5289694955718e-07), "B5.5");
        assert_eq!(xray_class(1.2e-6), "C1.2");
        assert_eq!(xray_class(2.0e-5), "M2.0");
        assert_eq!(xray_class(3.1e-4), "X3.1");
        assert_eq!(xray_class(4.0e-8), "A4.0");
        let json = r#"[
            {"time_tag":"2026-12-04T00:48:00Z","satellite":18,"flux":1e-9,"energy":"0.05-0.4nm"},
            {"time_tag":"2026-12-04T00:48:00Z","satellite":18,"flux":5.5289694955718e-07,"energy":"0.1-0.8nm"},
            {"time_tag":"2026-12-04T00:47:00Z","satellite":18,"flux":9.9e-06,"energy":"0.1-0.8nm"}
        ]"#;
        assert_eq!(
            parse_xray(json).unwrap(),
            ("B5.5".into(), "2026-12-04T00:48:00Z".into())
        );
    }
}
