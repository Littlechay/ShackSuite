//! The station's equipment: its radios and antennas, which of them are in use, and what to
//! assume of the station at the other end. The propagation model takes its power and
//! antennas from here (see [`crate::ionosphere::predict::Link`]), and logged QSOs record
//! them (ADIF `MY_RIG`, `MY_ANTENNA`, `TX_PWR`).
//!
//! Antennas are chosen by band: the one in use on a band is remembered, so moving from
//! 40 m to 20 m brings back the beam last used there.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::ionosphere::antenna::Antenna;
use crate::ionosphere::predict::{End, Link};
use crate::validate;

/// The most power accepted (W).
const MAX_POWER_W: f64 = 10_000.0;

/// A radio (or radio and amplifier) the station transmits with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Radio {
    /// Chosen by the client; unique among the radios.
    pub id: String,
    /// As it is to appear in the log (ADIF `MY_RIG`): "IC-7300", "K3 + KPA500".
    pub name: String,
    /// The power usually run (W): the starting value for a QSO's power.
    pub power_w: f64,
}

/// An antenna the station has.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct StationAntenna {
    /// Chosen by the client; unique among the antennas.
    pub id: String,
    /// As it is to appear in the log (ADIF `MY_ANTENNA`): "3-el SteppIR", "80 m dipole".
    pub name: String,
    /// The bands it is used on (ADIF band names); empty for any band.
    #[serde(default)]
    pub bands: Vec<String>,
    /// What the propagation model needs to know of it.
    pub antenna: Antenna,
}

/// What is in use now: chosen in the Logbook, shared by every client.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, ToSchema)]
pub struct InUse {
    /// The radio's id.
    #[serde(default)]
    pub radio: Option<String>,
    /// The power being run (W), when it differs from the radio's usual power.
    #[serde(default)]
    pub power_w: Option<f64>,
    /// The antenna last used on each band: band name to antenna id.
    #[serde(default)]
    pub antennas: BTreeMap<String, String>,
}

/// The station's equipment, and what is assumed at the other end.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Equipment {
    #[serde(default)]
    pub radios: Vec<Radio>,
    #[serde(default)]
    pub antennas: Vec<StationAntenna>,
    #[serde(default)]
    pub in_use: InUse,
    /// The station at the other end of a path, for forecasts: its power and antenna. By
    /// default 100 W into 2 dBi, the reference the model was tuned with.
    #[serde(default)]
    pub far_end: End,
    /// Forecasts count the weaker way: each station must hear the other for a QSO.
    #[serde(default = "yes")]
    pub two_way: bool,
}

fn yes() -> bool {
    true
}

impl Default for Equipment {
    fn default() -> Self {
        Self {
            radios: Vec::new(),
            antennas: Vec::new(),
            in_use: InUse::default(),
            far_end: End::default(),
            two_way: true,
        }
    }
}

/// What a QSO on a band records of the equipment.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, ToSchema)]
pub struct QsoEquipment {
    /// ADIF `MY_RIG`.
    pub rig: Option<String>,
    /// ADIF `MY_ANTENNA`.
    pub antenna: Option<String>,
    /// ADIF `TX_PWR` (W).
    pub power_w: Option<f64>,
}

impl Equipment {
    /// Whether anything has been set. With nothing set, forecasts use the reference stations
    /// one way, as before equipment could be set.
    pub fn is_set(&self) -> bool {
        !self.radios.is_empty() || !self.antennas.is_empty() || self.far_end != End::default()
    }

    pub fn radio(&self) -> Option<&Radio> {
        let chosen = self.in_use.radio.as_deref();
        chosen
            .and_then(|id| self.radios.iter().find(|r| r.id == id))
            .or_else(|| self.radios.first())
    }

    /// The power in use (W): as set in the Logbook, else the radio's usual power.
    pub fn power_w(&self) -> Option<f64> {
        self.in_use
            .power_w
            .or_else(|| self.radio().map(|r| r.power_w))
    }

    /// The antenna in use on a band: the one last chosen there, else the first that lists
    /// the band, else the first for any band.
    pub fn antenna_for(&self, band: &str) -> Option<&StationAntenna> {
        let covers = |a: &&StationAntenna| a.bands.is_empty() || a.bands.iter().any(|b| b == band);
        self.in_use
            .antennas
            .get(band)
            .and_then(|id| self.antennas.iter().find(|a| &a.id == id))
            .filter(covers)
            .or_else(|| {
                self.antennas
                    .iter()
                    .find(|a| a.bands.iter().any(|b| b == band))
            })
            .or_else(|| self.antennas.iter().find(|a| a.bands.is_empty()))
    }

    /// The stations at each end of a path on a band, for the propagation model. An empty band
    /// gives the antenna for any band (or the reference).
    pub fn link_for(&self, band: &str) -> Arc<Link> {
        if !self.is_set() {
            return Arc::new(Link::default());
        }
        let near = End {
            power_w: self.power_w().unwrap_or(100.0),
            antenna: self
                .antenna_for(band)
                .map(|a| a.antenna.clone())
                .unwrap_or_default(),
        };
        Arc::new(Link {
            near,
            far: self.far_end.clone(),
            two_way: self.two_way,
        })
    }

    /// What a QSO on `band` records of the equipment in use.
    pub fn for_qso(&self, band: &str) -> QsoEquipment {
        QsoEquipment {
            rig: self.radio().map(|r| r.name.clone()),
            antenna: self.antenna_for(band).map(|a| a.name.clone()),
            power_w: self.power_w(),
        }
    }

    /// Checks and tidies the equipment, returning every problem found.
    pub fn normalise(&mut self) -> Result<(), Vec<String>> {
        let mut errors = Vec::new();
        let power = |what: &str, w: f64, errors: &mut Vec<String>| {
            if !(0.01..=MAX_POWER_W).contains(&w) {
                errors.push(format!(
                    "{what}: power must be between 0.01 and {MAX_POWER_W} W"
                ));
            }
        };
        let mut ids = std::collections::HashSet::new();
        for r in &mut self.radios {
            r.id = r.id.trim().to_owned();
            r.name = r.name.trim().to_owned();
            let label = format!("radio '{}'", r.name);
            if r.id.is_empty() || !ids.insert(format!("r:{}", r.id)) {
                errors.push(format!("{label}: needs an id of its own"));
            }
            if validate::text(&r.name).is_err() || r.name.is_empty() {
                errors.push("every radio needs a name".to_owned());
            }
            power(&label, r.power_w, &mut errors);
        }
        for a in &mut self.antennas {
            a.id = a.id.trim().to_owned();
            a.name = a.name.trim().to_owned();
            let label = format!("antenna '{}'", a.name);
            if a.id.is_empty() || !ids.insert(format!("a:{}", a.id)) {
                errors.push(format!("{label}: needs an id of its own"));
            }
            if validate::text(&a.name).is_err() || a.name.is_empty() {
                errors.push("every antenna needs a name".to_owned());
            }
            let mut bands = Vec::new();
            for b in &a.bands {
                match validate::band(b) {
                    Ok(b) if validate::ADIF_BANDS.contains(&b.as_str()) => {
                        if !bands.contains(&b) {
                            bands.push(b);
                        }
                    }
                    _ => errors.push(format!("{label}: '{b}' isn't an ADIF band name")),
                }
            }
            bands.sort_by_key(|b| validate::band_order(b));
            a.bands = bands;
            a.antenna.azimuth_deg = a.antenna.azimuth_deg.rem_euclid(360.0);
            errors.extend(
                a.antenna
                    .problems()
                    .into_iter()
                    .map(|p| format!("{label}: {p}")),
            );
        }
        power("the far station", self.far_end.power_w, &mut errors);
        errors.extend(
            self.far_end
                .antenna
                .problems()
                .into_iter()
                .map(|p| format!("the far station's antenna: {p}")),
        );
        self.tidy_in_use(&mut errors);
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    /// Checks a new choice of what is in use against the equipment.
    pub fn set_in_use(&mut self, in_use: InUse) -> Result<(), Vec<String>> {
        self.in_use = in_use;
        let mut errors = Vec::new();
        self.tidy_in_use(&mut errors);
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    /// Drops choices of radios and antennas that no longer exist (the client may be behind),
    /// and reports a power out of range or an antenna chosen for a band it doesn't cover.
    fn tidy_in_use(&mut self, errors: &mut Vec<String>) {
        let in_use = &mut self.in_use;
        if let Some(id) = &in_use.radio
            && !self.radios.iter().any(|r| &r.id == id)
        {
            in_use.radio = None;
        }
        if let Some(w) = in_use.power_w
            && !(0.01..=MAX_POWER_W).contains(&w)
        {
            errors.push(format!("power must be between 0.01 and {MAX_POWER_W} W"));
        }
        let antennas = &self.antennas;
        let mut kept = BTreeMap::new();
        for (band, id) in std::mem::take(&mut in_use.antennas) {
            let Ok(band) = validate::band(&band) else {
                errors.push(format!("'{band}' isn't an ADIF band name"));
                continue;
            };
            match antennas.iter().find(|a| a.id == id) {
                Some(a) if a.bands.is_empty() || a.bands.contains(&band) => {
                    kept.insert(band, id);
                }
                Some(a) => errors.push(format!("{} isn't used on {band}", a.name)),
                None => {}
            }
        }
        in_use.antennas = kept;
    }
}

impl QsoEquipment {
    /// Adds what an ADIF record (one, as WSJT-X sends) lacks of the equipment: `MY_RIG`,
    /// `MY_ANTENNA` and `TX_PWR` are added only when the record doesn't have them already.
    pub fn add_to_adif(&self, adif: &str) -> String {
        let upper = adif.to_ascii_uppercase();
        let Some(eor) = upper.rfind("<EOR>") else {
            return adif.to_owned();
        };
        let mut extra = String::new();
        let mut add = |name: &str, value: Option<String>| {
            if let Some(v) = value.filter(|v| !v.is_empty())
                && !upper.contains(&format!("<{name}:"))
            {
                extra.push_str(&format!("<{name}:{}>{v} ", v.len()));
            }
        };
        add("MY_RIG", self.rig.clone());
        add("MY_ANTENNA", self.antenna.clone());
        add("TX_PWR", self.power_w.map(|w| format!("{w}")));
        format!("{}{extra}{}", &adif[..eor], &adif[eor..])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ionosphere::antenna::AntennaModel;

    fn kit() -> Equipment {
        let ant = |id: &str, name: &str, bands: &[&str], model| StationAntenna {
            id: id.into(),
            name: name.into(),
            bands: bands.iter().map(|b| (*b).into()).collect(),
            antenna: Antenna {
                model,
                ..Antenna::default()
            },
        };
        Equipment {
            radios: vec![
                Radio {
                    id: "a".into(),
                    name: "IC-7300".into(),
                    power_w: 100.0,
                },
                Radio {
                    id: "b".into(),
                    name: "KX2".into(),
                    power_w: 10.0,
                },
            ],
            antennas: vec![
                ant(
                    "beam",
                    "3-el Yagi",
                    &["20m", "15m", "10m"],
                    AntennaModel::Yagi {
                        elements: 3,
                        height_m: 15.0,
                    },
                ),
                ant(
                    "dip",
                    "Fan dipole",
                    &["40m", "20m"],
                    AntennaModel::Dipole { height_m: 12.0 },
                ),
                ant(
                    "vert",
                    "Vertical",
                    &[],
                    AntennaModel::Vertical {
                        base_m: 0.0,
                        radials: Default::default(),
                    },
                ),
            ],
            ..Equipment::default()
        }
    }

    #[test]
    fn antennas_are_chosen_by_band_and_remembered() {
        let mut e = kit();
        assert_eq!(e.antenna_for("20m").unwrap().id, "beam");
        assert_eq!(e.antenna_for("40m").unwrap().id, "dip");
        assert_eq!(e.antenna_for("160m").unwrap().id, "vert");
        e.set_in_use(InUse {
            antennas: [("20m".to_owned(), "dip".to_owned())].into(),
            ..InUse::default()
        })
        .unwrap();
        assert_eq!(e.antenna_for("20m").unwrap().id, "dip");
        assert_eq!(e.antenna_for("15m").unwrap().id, "beam");
    }

    #[test]
    fn power_comes_from_the_radio_unless_set() {
        let mut e = kit();
        assert_eq!(e.power_w(), Some(100.0));
        e.in_use.radio = Some("b".into());
        assert_eq!(e.for_qso("20m").rig.as_deref(), Some("KX2"));
        assert_eq!(e.power_w(), Some(10.0));
        e.in_use.power_w = Some(5.0);
        assert_eq!(e.link_for("20m").near.power_w, 5.0);
        assert!(e.link_for("20m").two_way);
    }

    #[test]
    fn nothing_set_is_the_reference_one_way() {
        assert_eq!(*Equipment::default().link_for("20m"), Link::default());
    }

    #[test]
    fn problems_are_all_reported_and_stale_choices_dropped() {
        let mut e = kit();
        e.radios[1].id = "a".into();
        e.antennas[0].bands.push("21m".into());
        e.in_use.radio = Some("gone".into());
        e.in_use.antennas.insert("20m".into(), "gone".into());
        let errors = e.normalise().unwrap_err();
        assert_eq!(errors.len(), 2, "{errors:?}");
        assert_eq!(e.in_use.radio, None);
        assert!(e.in_use.antennas.is_empty());
        // An antenna can't be put on a band it doesn't cover.
        let mut e = kit();
        let errors = e
            .set_in_use(InUse {
                antennas: [("40m".to_owned(), "beam".to_owned())].into(),
                ..InUse::default()
            })
            .unwrap_err();
        assert!(errors[0].contains("isn't used on 40m"), "{errors:?}");
    }

    #[test]
    fn adif_gets_what_it_lacks() {
        let q = kit().for_qso("20m");
        let adif = q.add_to_adif("<CALL:5>K1ABC <TX_PWR:2>50 <eor>\n");
        assert_eq!(
            adif,
            "<CALL:5>K1ABC <TX_PWR:2>50 <MY_RIG:7>IC-7300 <MY_ANTENNA:9>3-el Yagi <eor>\n"
        );
        assert_eq!(q.add_to_adif("no record"), "no record");
    }

    #[test]
    fn missing_fields_take_defaults() {
        let e: Equipment = serde_json::from_str("{}").unwrap();
        assert_eq!(e, Equipment::default());
        assert!(e.two_way);
    }
}
