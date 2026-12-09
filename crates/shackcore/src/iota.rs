//! Islands on the Air: the IOTA directory, and spotting QSOs that may count for an IOTA group
//! although the log has no IOTA reference for them.
//!
//! The IOTA programme publishes its directory as JSON files (`groups.json`,
//! `dxcc_matches_one_iota.json`, and more), for personal, non-commercial use: the server
//! downloads them on the user's own computer rather than shipping them. Each group has a
//! DXCC entity and a latitude and longitude box. Some DXCC entities are a single IOTA group
//! (Bermuda is NA-005), so every QSO with them counts.
//!
//! The finder weighs three kinds of evidence for a QSO with no IOTA reference:
//!
//! - **one-IOTA countries:** the QSO's DXCC entity is a single IOTA group. Sure.
//! - **the callbook:** QRZ.com gives an IOTA reference for the callsign. That describes the
//!   station as it is now, not necessarily where it was for the QSO, so it is only likely, and
//!   only taken when the group belongs to the QSO's DXCC entity.
//! - **the grid:** the QSO's grid square falls inside groups' boxes in its DXCC entity. Boxes
//!   often take in the mainland coast too, so this is likely only for a six-character grid in
//!   exactly one box, and otherwise possible.
//!
//! Two kinds agreeing make a group sure. Nothing is applied by itself: the suggestions are
//! listed for the user to review.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// An IOTA group from the directory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IotaGroup {
    /// `AF-001`.
    pub refno: String,
    pub name: String,
    /// The DXCC entities the group is in (Great Britain's is in three).
    pub dxcc: Vec<i64>,
    /// The two latitudes and two longitudes bounding the group, in whatever order the
    /// directory gives them.
    pub lat: (f64, f64),
    pub lon: (f64, f64),
    /// Activations need extra documentation.
    pub whitelist: bool,
    pub comment: String,
}

impl IotaGroup {
    /// A main island (or Australia), whose own stations count: the directory says "main
    /// island and coastal islands not qualifying for other groups", or the like.
    pub fn is_main_island(&self) -> bool {
        let c = self.comment.to_ascii_lowercase();
        c.contains("main island")
            || c.contains("continent of")
            || c.contains("not qualifying for other")
    }

    /// A group of coastal islands, whose box takes in the mainland coast it lies off.
    pub fn is_coastal(&self) -> bool {
        self.name.to_ascii_lowercase().contains("coastal")
    }

    pub fn in_dxcc(&self, dxcc: Option<i64>) -> bool {
        match dxcc {
            Some(d) => self.dxcc.is_empty() || self.dxcc.contains(&d),
            None => true,
        }
    }

    /// Whether a point is inside the group's box. The box runs the short way round between
    /// its two longitudes (across the 180° line if that is shorter); one spanning the whole
    /// circle (Antarctica's) takes in every longitude.
    pub fn contains(&self, lat: f64, lon: f64) -> bool {
        let (south, north) = min_max(self.lat);
        if lat < south || lat > north {
            return false;
        }
        let (a, b) = self.lon;
        let span = (b - a).abs();
        if span >= 359.0 {
            return true;
        }
        let (west, east) = min_max((a, b));
        if span <= 180.0 {
            lon >= west && lon <= east
        } else {
            // Across the 180° line: east of the larger, or west of the smaller.
            lon >= east || lon <= west
        }
    }
}

fn min_max((a, b): (f64, f64)) -> (f64, f64) {
    if a <= b { (a, b) } else { (b, a) }
}

#[derive(Deserialize)]
struct RawGroup {
    refno: String,
    name: String,
    #[serde(default)]
    dxcc_num: String,
    latitude_max: String,
    latitude_min: String,
    longitude_max: String,
    longitude_min: String,
    #[serde(default)]
    whitelist: String,
    #[serde(default)]
    comment: String,
}

#[derive(Deserialize)]
struct RawMatch {
    dxcc_num: String,
    refno: String,
}

/// Checks an IOTA reference: two letters, a dash, three digits (`OC-036`).
pub fn valid_refno(refno: &str) -> Option<String> {
    let r = refno.trim().to_ascii_uppercase();
    let b = r.as_bytes();
    let ok = b.len() == 6
        && ["AF", "AN", "AS", "EU", "NA", "OC", "SA"].contains(&&r[..2])
        && b[2] == b'-'
        && b[3..].iter().all(u8::is_ascii_digit);
    ok.then_some(r)
}

fn number(text: &str) -> Option<f64> {
    text.trim().parse().ok()
}

/// Reads `groups.json`.
pub fn parse_groups(json: &str) -> Result<Vec<IotaGroup>, String> {
    let raw: Vec<RawGroup> = serde_json::from_str(json)
        .map_err(|e| format!("the IOTA group list couldn't be read: {e}"))?;
    let groups: Vec<IotaGroup> = raw
        .into_iter()
        .filter_map(|g| {
            Some(IotaGroup {
                refno: valid_refno(&g.refno)?,
                name: g.name.trim().to_owned(),
                dxcc: g
                    .dxcc_num
                    .split(',')
                    .filter_map(|d| d.trim().parse().ok())
                    .collect(),
                lat: (number(&g.latitude_min)?, number(&g.latitude_max)?),
                lon: (number(&g.longitude_min)?, number(&g.longitude_max)?),
                whitelist: g.whitelist.trim() == "1",
                comment: g.comment.trim().to_owned(),
            })
        })
        .collect();
    if groups.is_empty() {
        return Err("the IOTA group list had no groups in it".into());
    }
    Ok(groups)
}

/// Reads `dxcc_matches_one_iota.json`: DXCC entity number to IOTA reference.
pub fn parse_one_iota(json: &str) -> Result<Vec<(i64, String)>, String> {
    let raw: Vec<RawMatch> = serde_json::from_str(json)
        .map_err(|e| format!("the list of one-IOTA countries couldn't be read: {e}"))?;
    Ok(raw
        .into_iter()
        .filter_map(|m| Some((m.dxcc_num.trim().parse().ok()?, valid_refno(&m.refno)?)))
        .collect())
}

/// How sure a suggestion is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum IotaStrength {
    Possible,
    Likely,
    Sure,
}

/// One group a QSO may count for, and why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct IotaCandidate {
    pub refno: String,
    pub name: String,
    pub strength: IotaStrength,
    pub reasons: Vec<String>,
    /// Activations of this group need extra documentation.
    pub whitelist: bool,
    /// The directory's note on the group, if any.
    pub comment: String,
}

/// A QSO with no IOTA reference that may count for a group.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct IotaSuggestion {
    pub qso_id: i64,
    pub callsign: String,
    pub qso_date: String,
    pub band: Option<String>,
    pub mode: String,
    pub country: Option<String>,
    pub grid: Option<String>,
    /// Best first.
    pub candidates: Vec<IotaCandidate>,
}

/// How the IOTA directory stands.
#[derive(Debug, Clone, Default, PartialEq, Serialize, ToSchema)]
pub struct IotaStatus {
    /// Groups in the directory (0 until it is downloaded).
    pub groups: i64,
    /// DXCC entities that are a single IOTA group.
    pub one_iota_countries: i64,
    /// When the directory was last loaded.
    pub updated_at: Option<String>,
    /// QSOs with an IOTA reference.
    pub qsos_with_iota: i64,
    /// QSOs marked as not counting, so the finder leaves them out.
    pub dismissed: i64,
}

/// What the finder needs to know about a QSO.
#[derive(Debug, Clone, Default)]
pub struct QsoFacts {
    pub id: i64,
    pub callsign: String,
    pub qso_date: String,
    pub band: Option<String>,
    pub mode: String,
    pub country: Option<String>,
    pub dxcc: Option<i64>,
    pub grid: Option<String>,
    /// The IOTA reference QRZ.com gives for the callsign, if any.
    pub callbook_iota: Option<String>,
}

/// The directory, indexed for the finder.
#[derive(Debug, Clone, Default)]
pub struct Directory {
    groups: HashMap<String, IotaGroup>,
    by_dxcc: HashMap<i64, Vec<String>>,
    one_iota: HashMap<i64, String>,
}

impl Directory {
    pub fn new(groups: Vec<IotaGroup>, one_iota: Vec<(i64, String)>) -> Self {
        let mut by_dxcc: HashMap<i64, Vec<String>> = HashMap::new();
        for g in &groups {
            for d in &g.dxcc {
                by_dxcc.entry(*d).or_default().push(g.refno.clone());
            }
        }
        Self {
            groups: groups.into_iter().map(|g| (g.refno.clone(), g)).collect(),
            by_dxcc,
            one_iota: one_iota.into_iter().collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    pub fn group(&self, refno: &str) -> Option<&IotaGroup> {
        self.groups.get(refno)
    }

    /// The groups a QSO may count for, best first; `None` if there's no evidence.
    pub fn suggest(&self, qso: &QsoFacts) -> Option<IotaSuggestion> {
        let mut found: Vec<IotaCandidate> = Vec::new();
        let mut add = |group: &IotaGroup, strength: IotaStrength, reason: String| {
            match found.iter_mut().find(|c| c.refno == group.refno) {
                Some(c) => {
                    // Two kinds of evidence agreeing make it sure.
                    c.strength =
                        if c.strength >= IotaStrength::Likely || strength >= IotaStrength::Likely {
                            IotaStrength::Sure
                        } else {
                            c.strength.max(strength)
                        };
                    c.reasons.push(reason);
                }
                None => found.push(IotaCandidate {
                    refno: group.refno.clone(),
                    name: group.name.clone(),
                    strength,
                    reasons: vec![reason],
                    whitelist: group.whitelist,
                    comment: group.comment.clone(),
                }),
            }
        };
        let country = qso.country.clone().unwrap_or_else(|| "this country".into());

        if let Some(d) = qso.dxcc
            && let Some(refno) = self.one_iota.get(&d)
            && let Some(g) = self.groups.get(refno)
        {
            add(
                g,
                IotaStrength::Sure,
                format!("All of {country} is one IOTA group"),
            );
        }

        if let Some(r) = qso.callbook_iota.as_deref().and_then(valid_refno)
            && let Some(g) = self.groups.get(&r)
            && g.in_dxcc(qso.dxcc)
        {
            add(
                g,
                IotaStrength::Likely,
                format!(
                    "QRZ.com gives {r} for {} (where they are now)",
                    qso.callsign
                ),
            );
        }

        if let Some(grid) = qso.grid.as_deref()
            && let Some((lat, lon)) = crate::geo::locator_centre(grid)
        {
            let pool: Vec<&IotaGroup> = match qso.dxcc.and_then(|d| self.by_dxcc.get(&d)) {
                Some(refs) => refs.iter().filter_map(|r| self.groups.get(r)).collect(),
                // With no DXCC entity, any group will do, but only as a possibility.
                None => self.groups.values().collect(),
            };
            let inside: Vec<&IotaGroup> =
                pool.into_iter().filter(|g| g.contains(lat, lon)).collect();
            let fine = grid.trim().len() >= 6 && qso.dxcc.is_some();
            // A point in a main island's box is most likely on the main island: the boxes of
            // its coastal groups overlap it. Coastal groups' boxes take in the mainland coast,
            // so they are never more than possible from the grid alone.
            let mains = inside.iter().filter(|g| g.is_main_island()).count();
            let others = inside.iter().filter(|g| !g.is_coastal()).count();
            for g in &inside {
                let alone = if g.is_main_island() {
                    mains == 1
                } else {
                    others == 1
                };
                let strength = if fine && alone && !g.is_coastal() {
                    IotaStrength::Likely
                } else {
                    IotaStrength::Possible
                };
                let shared = if inside.len() > 1 {
                    format!(", as are {} other groups", inside.len() - 1)
                } else {
                    String::new()
                };
                let what = if g.is_coastal() {
                    " (its area takes in the mainland coast too)"
                } else {
                    ""
                };
                add(
                    g,
                    strength,
                    format!(
                        "Grid {} is inside the group's area{shared}{what}",
                        grid.trim().to_ascii_uppercase()
                    ),
                );
            }
        }

        if found.is_empty() {
            return None;
        }
        found.sort_by(|a, b| b.strength.cmp(&a.strength).then(a.refno.cmp(&b.refno)));
        Some(IotaSuggestion {
            qso_id: qso.id,
            callsign: qso.callsign.clone(),
            qso_date: qso.qso_date.clone(),
            band: qso.band.clone(),
            mode: qso.mode.clone(),
            country: qso.country.clone(),
            grid: qso.grid.clone(),
            candidates: found,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GROUPS: &str = r#"[
        {"refno":"NA-005","name":"Bermuda","dxcc_num":"64","latitude_max":"32.50","latitude_min":"32.17","longitude_max":"-65.00","longitude_min":"-64.50","grp_region":"","whitelist":"0","pc_credited":"75.0","comment":""},
        {"refno":"OC-036","name":"North Island","dxcc_num":"170","latitude_max":"-41.67","latitude_min":"-34.35","longitude_max":"178.60","longitude_min":"172.60","grp_region":"","whitelist":"0","pc_credited":"80.7","comment":"Main island and coastal islands not qualifying for other groups"},
        {"refno":"OC-201","name":"North Island-s Coastal Islands","dxcc_num":"170","latitude_max":"-41.67","latitude_min":"-34.08","longitude_max":"178.75","longitude_min":"172.00","grp_region":"","whitelist":"0","pc_credited":"45.2","comment":""},
        {"refno":"OC-134","name":"South Island","dxcc_num":"170","latitude_max":"-47.33","latitude_min":"-40.33","longitude_max":"174.50","longitude_min":"166.25","grp_region":"","whitelist":"0","pc_credited":"70.0","comment":""},
        {"refno":"AS-027","name":"Wrangel Island","dxcc_num":"15","latitude_max":"71.75","latitude_min":"70.75","longitude_max":"-175.25","longitude_min":"178.25","grp_region":"","whitelist":"0","pc_credited":"30.0","comment":""},
        {"refno":"AN-016","name":"Antarctica","dxcc_num":"13","latitude_max":"-60.00","latitude_min":"-90.00","longitude_max":"180.00","longitude_min":"-180.00","grp_region":"","whitelist":"0","pc_credited":"90.0","comment":""},
        {"refno":"XX-1","name":"Broken","dxcc_num":"1","latitude_max":"","latitude_min":"","longitude_max":"","longitude_min":"","grp_region":"","whitelist":"0","pc_credited":"0","comment":""}
    ]"#;

    fn directory() -> Directory {
        let groups = parse_groups(GROUPS).unwrap();
        let one = parse_one_iota(r#"[{"dxcc_num":"64","refno":"NA-005"}]"#).unwrap();
        Directory::new(groups, one)
    }

    fn qso(dxcc: Option<i64>, grid: Option<&str>, callbook: Option<&str>) -> QsoFacts {
        QsoFacts {
            id: 1,
            callsign: "ZL2AB".into(),
            qso_date: "2026-12-01".into(),
            mode: "FT8".into(),
            dxcc,
            grid: grid.map(str::to_owned),
            callbook_iota: callbook.map(str::to_owned),
            ..QsoFacts::default()
        }
    }

    #[test]
    fn the_directory_is_read() {
        let groups = parse_groups(GROUPS).unwrap();
        assert_eq!(groups.len(), 6, "the broken one is left out");
        let gb = parse_groups(r#"[{"refno":"EU-005","name":"Great Britain","dxcc_num":"223,294,279","latitude_max":"58.67","latitude_min":"49.83","longitude_max":"1.83","longitude_min":"-6.25","whitelist":"0","comment":""}]"#).unwrap();
        assert_eq!(gb[0].dxcc, [223, 294, 279]);
        assert!(parse_groups("<html>").is_err());
        assert_eq!(valid_refno(" oc-036 ").as_deref(), Some("OC-036"));
        assert_eq!(valid_refno("OC-36"), None);
    }

    #[test]
    fn boxes_work_whichever_way_round_and_across_the_date_line() {
        let d = directory();
        assert!(d.group("NA-005").unwrap().contains(32.3, -64.8));
        assert!(!d.group("NA-005").unwrap().contains(32.3, -66.0));
        let wrangel = d.group("AS-027").unwrap();
        assert!(wrangel.contains(71.2, 179.5));
        assert!(wrangel.contains(71.2, -178.0));
        assert!(!wrangel.contains(71.2, 0.0));
        assert!(d.group("AN-016").unwrap().contains(-75.0, 12.0));
    }

    #[test]
    fn a_one_iota_country_is_sure() {
        let s = directory().suggest(&qso(Some(64), None, None)).unwrap();
        assert_eq!(s.candidates[0].refno, "NA-005");
        assert_eq!(s.candidates[0].strength, IotaStrength::Sure);
    }

    #[test]
    fn the_callbook_is_likely_and_must_be_in_the_same_country() {
        let s = directory()
            .suggest(&qso(Some(170), None, Some("OC-134")))
            .unwrap();
        assert_eq!(s.candidates[0].strength, IotaStrength::Likely);
        assert!(
            directory()
                .suggest(&qso(Some(291), None, Some("OC-134")))
                .is_none(),
            "a ZL IOTA for a QSO with the USA is somewhere else now"
        );
    }

    #[test]
    fn grids_give_possibilities_and_agreement_makes_sure() {
        // Auckland: inside the North Island's box and its coastal islands'. The main island
        // is likely; the coastal islands only possible.
        let s = directory()
            .suggest(&qso(Some(170), Some("RF73ja"), None))
            .unwrap();
        assert_eq!(s.candidates.len(), 2);
        assert_eq!(
            (s.candidates[0].refno.as_str(), s.candidates[0].strength),
            ("OC-036", IotaStrength::Likely)
        );
        assert_eq!(
            (s.candidates[1].refno.as_str(), s.candidates[1].strength),
            ("OC-201", IotaStrength::Possible)
        );
        // With a four-character grid, nothing is more than possible.
        let s = directory()
            .suggest(&qso(Some(170), Some("RF73"), None))
            .unwrap();
        assert!(
            s.candidates
                .iter()
                .all(|c| c.strength == IotaStrength::Possible)
        );
        // Christchurch, six characters, in one box: likely; with the callbook too: sure.
        let s = directory()
            .suggest(&qso(Some(170), Some("RE66hl"), None))
            .unwrap();
        assert_eq!(
            (s.candidates[0].refno.as_str(), s.candidates[0].strength),
            ("OC-134", IotaStrength::Likely)
        );
        let s = directory()
            .suggest(&qso(Some(170), Some("RE66hl"), Some("OC-134")))
            .unwrap();
        assert_eq!(s.candidates[0].strength, IotaStrength::Sure);
        assert_eq!(s.candidates[0].reasons.len(), 2);
        // A grid in no group's area says nothing.
        assert!(
            directory()
                .suggest(&qso(Some(291), Some("FN20"), None))
                .is_none()
        );
    }
}
