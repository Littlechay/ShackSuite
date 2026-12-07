//! Award progress: what the log has worked and confirmed towards each award, worked out from
//! the same per-QSO [`Mark`]s that shade the map.
//!
//! "Confirmed" is whatever the operator counts (the award settings' sources), so this is
//! personal progress rather than what a sponsor would credit. Each award has targets (DXCC
//! entities, zones, states...) and, for the slot views, bands and mode groups.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::awards::US_STATES;
use crate::history::{Mark, MarkFilter};
use crate::spot::ModeGroup;

/// The awards progress is shown for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProgressAward {
    /// DXCC entities.
    Dxcc,
    /// DXCC Challenge: entity-band slots on 160 to 6 m.
    Challenge,
    /// Worked All Zones: the 40 CQ zones.
    Waz,
    /// ITU zones, 1 to 90.
    Itu,
    /// Worked All States: the 50 US states.
    Was,
    /// Worked All Continents.
    Wac,
    /// WPX prefixes.
    Wpx,
    /// Islands On The Air.
    Iota,
    /// Parks On The Air (as a hunter).
    Pota,
    /// Summits On The Air (as a chaser).
    Sota,
    /// Four-character grid squares.
    Grids,
}

impl ProgressAward {
    pub const ALL: [ProgressAward; 11] = [
        Self::Dxcc,
        Self::Challenge,
        Self::Waz,
        Self::Itu,
        Self::Was,
        Self::Wac,
        Self::Wpx,
        Self::Iota,
        Self::Pota,
        Self::Sota,
        Self::Grids,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Dxcc => "DXCC",
            Self::Challenge => "DXCC Challenge",
            Self::Waz => "Worked All Zones",
            Self::Itu => "ITU zones",
            Self::Was => "Worked All States",
            Self::Wac => "Worked All Continents",
            Self::Wpx => "WPX prefixes",
            Self::Iota => "IOTA islands",
            Self::Pota => "POTA parks",
            Self::Sota => "SOTA summits",
            Self::Grids => "Grid squares",
        }
    }

    /// The milestones worth celebrating, ascending.
    fn milestones(self, target: Option<usize>) -> Vec<usize> {
        let mut m: Vec<usize> = match self {
            Self::Dxcc => vec![25, 50, 100, 150, 200, 250, 300, 325],
            Self::Challenge => (1..=30).map(|i| i * 100).collect(),
            Self::Waz => vec![10, 20, 30, 40],
            Self::Itu => vec![25, 50, 75],
            Self::Was => vec![10, 25, 40, 50],
            Self::Wac => vec![6],
            Self::Wpx => vec![300, 400, 500, 600, 700, 800, 900, 1000, 1500, 2000, 3000],
            Self::Iota => vec![100, 200, 300, 400, 500, 600, 700, 800, 900, 1000],
            Self::Pota => vec![10, 25, 50, 100, 250, 500, 1000, 2500, 5000],
            Self::Sota => vec![10, 25, 50, 100, 250, 500, 1000],
            Self::Grids => vec![50, 100, 200, 300, 400, 500, 750, 1000, 1500, 2000],
        };
        if let Some(t) = target {
            m.retain(|&x| x <= t);
            if m.last() != Some(&t) {
                m.push(t);
            }
        }
        m
    }
}

/// The bands DXCC Challenge counts.
pub const CHALLENGE_BANDS: [&str; 10] = [
    "160m", "80m", "40m", "30m", "20m", "17m", "15m", "12m", "10m", "6m",
];

/// Bands in frequency order, for ordering slot columns.
const BAND_ORDER: [&str; 27] = [
    "2190m", "630m", "560m", "160m", "80m", "60m", "40m", "30m", "20m", "17m", "15m", "12m", "10m",
    "8m", "6m", "5m", "4m", "2m", "1.25m", "70cm", "33cm", "23cm", "13cm", "9cm", "6cm", "3cm",
    "1.25cm",
];

fn band_rank(band: &str) -> usize {
    BAND_ORDER
        .iter()
        .position(|b| b.eq_ignore_ascii_case(band))
        .unwrap_or(BAND_ORDER.len())
}

/// A DXCC entity, for naming targets.
#[derive(Debug, Clone)]
pub struct EntityName {
    pub prefix: String,
    pub name: String,
}

/// How far one slot (a band or a mode group) has got.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct SlotCount {
    /// `20m`, or `CW`, `phone`, `digital`.
    pub slot: String,
    pub worked: usize,
    pub confirmed: usize,
}

/// One target of an award: an entity, a zone, a state, a park.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ProgressItem {
    /// `ZL`, `25`, `NV`, `K-1234`.
    pub key: String,
    /// How it is shown: `New Zealand`, `CQ zone 25`, `NV`.
    pub label: String,
    pub worked: bool,
    pub confirmed: bool,
    /// QSOs that count for it.
    pub qsos: usize,
    /// The first QSO's date, `YYYY-MM-DD`.
    pub first: Option<String>,
    /// Bands worked, in frequency order, and the confirmed ones among them.
    pub bands: Vec<String>,
    pub bands_confirmed: Vec<String>,
    /// Mode groups worked (`CW`, `phone`, `digital`), and the confirmed ones.
    pub modes: Vec<String>,
    pub modes_confirmed: Vec<String>,
}

/// A target newly worked, for "latest" lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct NewOne {
    pub key: String,
    pub label: String,
    pub date: String,
    pub call: String,
}

/// Progress towards one award.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct AwardProgress {
    pub award: ProgressAward,
    pub name: String,
    /// How many there are to get, when the award has a fixed list (340 DXCC entities, 40
    /// zones); absent for open-ended ones (prefixes, parks).
    pub target: Option<usize>,
    pub worked: usize,
    pub confirmed: usize,
    /// The next milestone above `confirmed`, if any.
    pub next_milestone: Option<usize>,
    /// The highest milestone reached by `confirmed`, if any.
    pub milestone_reached: Option<usize>,
    /// Per band, in frequency order: targets worked and confirmed on it.
    pub bands: Vec<SlotCount>,
    /// Per mode group.
    pub modes: Vec<SlotCount>,
    /// The latest targets worked for the first time, newest first (up to 8).
    pub latest: Vec<NewOne>,
    /// Every target, worked or not (fixed lists) or worked (open-ended), in list order. Left
    /// empty in summaries.
    pub items: Vec<ProgressItem>,
}

#[derive(Default)]
struct Acc {
    worked: bool,
    confirmed: bool,
    qsos: usize,
    first: Option<(String, String, String)>, // date, time, call
    bands: BTreeMap<String, bool>,
    modes: BTreeMap<&'static str, bool>,
}

impl Acc {
    fn add(&mut self, m: &Mark) {
        self.worked = true;
        self.confirmed |= m.confirmed;
        self.qsos += 1;
        let when = (m.date.clone(), m.time.clone(), m.call.clone());
        if self
            .first
            .as_ref()
            .is_none_or(|f| (&when.0, &when.1) < (&f.0, &f.1))
        {
            self.first = Some(when);
        }
        if let Some(b) = &m.band {
            *self.bands.entry(b.to_ascii_lowercase()).or_default() |= m.confirmed;
        }
        *self.modes.entry(ModeGroup::of(&m.mode).name()).or_default() |= m.confirmed;
    }
}

/// The targets one QSO counts for, under an award.
fn keys(award: ProgressAward, m: &Mark) -> Vec<String> {
    match award {
        ProgressAward::Dxcc | ProgressAward::Challenge => m.entity.iter().cloned().collect(),
        ProgressAward::Waz => {
            m.cq.filter(|z| (1..=40).contains(z))
                .map(|z| z.to_string())
                .into_iter()
                .collect()
        }
        ProgressAward::Itu => m
            .itu
            .filter(|z| (1..=90).contains(z))
            .map(|z| z.to_string())
            .into_iter()
            .collect(),
        ProgressAward::Was => m
            .region
            .as_deref()
            .and_then(|r| r.strip_prefix("US-"))
            .filter(|s| US_STATES.contains(s))
            .map(str::to_owned)
            .into_iter()
            .collect(),
        ProgressAward::Wac => m
            .continent
            .as_deref()
            .filter(|c| ["AF", "AS", "EU", "NA", "OC", "SA"].contains(c))
            .map(str::to_owned)
            .into_iter()
            .collect(),
        ProgressAward::Wpx => m.prefix.iter().cloned().collect(),
        ProgressAward::Iota => m.iota.iter().cloned().collect(),
        ProgressAward::Pota => m.pota.clone(),
        ProgressAward::Sota => m.sota.iter().cloned().collect(),
        ProgressAward::Grids => m.grid.iter().map(|g| g[..4].to_owned()).collect(),
    }
}

const CONTINENTS: [(&str, &str); 6] = [
    ("AF", "Africa"),
    ("AS", "Asia"),
    ("EU", "Europe"),
    ("NA", "North America"),
    ("OC", "Oceania"),
    ("SA", "South America"),
];

/// The fixed list of targets, if the award has one, as (key, label).
fn fixed_targets(award: ProgressAward, entities: &[EntityName]) -> Option<Vec<(String, String)>> {
    match award {
        ProgressAward::Dxcc | ProgressAward::Challenge => {
            if entities.is_empty() {
                return None;
            }
            let mut list: Vec<(String, String)> = entities
                .iter()
                .map(|e| (e.prefix.clone(), e.name.clone()))
                .collect();
            list.sort_by(|a, b| a.1.cmp(&b.1));
            Some(list)
        }
        ProgressAward::Waz => Some(
            (1..=40)
                .map(|z| (z.to_string(), format!("CQ zone {z}")))
                .collect(),
        ),
        ProgressAward::Itu => Some(
            (1..=90)
                .map(|z| (z.to_string(), format!("ITU zone {z}")))
                .collect(),
        ),
        ProgressAward::Was => Some(
            US_STATES
                .iter()
                .map(|s| (s.to_string(), s.to_string()))
                .collect(),
        ),
        ProgressAward::Wac => Some(
            CONTINENTS
                .iter()
                .map(|(k, n)| (k.to_string(), n.to_string()))
                .collect(),
        ),
        _ => None,
    }
}

fn milestone(
    award: ProgressAward,
    target: Option<usize>,
    confirmed: usize,
) -> (Option<usize>, Option<usize>) {
    let ms = award.milestones(target);
    let reached = ms.iter().copied().filter(|&m| m <= confirmed).max();
    let next = ms.iter().copied().find(|&m| m > confirmed);
    (next, reached)
}

/// Progress towards one award from the QSOs the filter keeps. With `detail`, every target is
/// listed in `items`.
pub fn progress(
    marks: &[Mark],
    award: ProgressAward,
    filter: &MarkFilter,
    entities: &[EntityName],
    detail: bool,
) -> AwardProgress {
    let kept: Vec<&Mark> = marks.iter().filter(|m| filter.keeps(m)).collect();
    if award == ProgressAward::Challenge {
        return challenge(&kept, entities);
    }
    let mut accs: BTreeMap<String, Acc> = BTreeMap::new();
    for m in &kept {
        for key in keys(award, m) {
            accs.entry(key).or_default().add(m);
        }
    }
    let fixed = fixed_targets(award, entities);
    let target = fixed.as_ref().map(Vec::len);
    let labels: BTreeMap<String, String> = fixed.iter().flatten().cloned().collect();
    // Worked targets off a fixed list (a deleted entity, say) still count as worked.
    let worked = accs.len();
    let confirmed = accs.values().filter(|a| a.confirmed).count();

    let mut bands: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut modes: BTreeMap<&'static str, (usize, usize)> = BTreeMap::new();
    for acc in accs.values() {
        for (b, c) in &acc.bands {
            let e = bands.entry(b.clone()).or_default();
            e.0 += 1;
            e.1 += usize::from(*c);
        }
        for (g, c) in &acc.modes {
            let e = modes.entry(g).or_default();
            e.0 += 1;
            e.1 += usize::from(*c);
        }
    }
    let label = |key: &str| -> String {
        labels.get(key).cloned().unwrap_or_else(|| match award {
            ProgressAward::Waz => format!("CQ zone {key}"),
            ProgressAward::Itu => format!("ITU zone {key}"),
            _ => key.to_owned(),
        })
    };
    let mut latest: Vec<NewOne> = accs
        .iter()
        .filter_map(|(k, a)| {
            let (date, _, call) = a.first.clone()?;
            Some(NewOne {
                key: k.clone(),
                label: label(k),
                date,
                call,
            })
        })
        .collect();
    latest.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.key.cmp(&b.key)));
    latest.truncate(8);

    let item = |key: &str, acc: Option<&Acc>| -> ProgressItem {
        let mut bands: Vec<(String, bool)> = acc
            .map(|a| a.bands.iter().map(|(b, c)| (b.clone(), *c)).collect())
            .unwrap_or_default();
        bands.sort_by_key(|(b, _)| band_rank(b));
        let modes: Vec<(&str, bool)> = acc
            .map(|a| a.modes.iter().map(|(m, c)| (*m, *c)).collect())
            .unwrap_or_default();
        ProgressItem {
            key: key.to_owned(),
            label: label(key),
            worked: acc.is_some_and(|a| a.worked),
            confirmed: acc.is_some_and(|a| a.confirmed),
            qsos: acc.map_or(0, |a| a.qsos),
            first: acc.and_then(|a| a.first.as_ref().map(|f| f.0.clone())),
            bands_confirmed: bands
                .iter()
                .filter(|(_, c)| *c)
                .map(|(b, _)| b.clone())
                .collect(),
            bands: bands.into_iter().map(|(b, _)| b).collect(),
            modes_confirmed: modes
                .iter()
                .filter(|(_, c)| *c)
                .map(|(m, _)| m.to_string())
                .collect(),
            modes: modes.into_iter().map(|(m, _)| m.to_string()).collect(),
        }
    };
    let items = if !detail {
        Vec::new()
    } else if let Some(list) = &fixed {
        let mut out: Vec<ProgressItem> = list.iter().map(|(k, _)| item(k, accs.get(k))).collect();
        for (k, a) in &accs {
            if !labels.contains_key(k) {
                out.push(item(k, Some(a)));
            }
        }
        out
    } else {
        accs.iter().map(|(k, a)| item(k, Some(a))).collect()
    };
    let (next_milestone, milestone_reached) = milestone(award, target, confirmed);
    AwardProgress {
        award,
        name: award.name().to_owned(),
        target,
        worked,
        confirmed,
        next_milestone,
        milestone_reached,
        bands: slot_counts(bands),
        modes: ["CW", "phone", "digital"]
            .iter()
            .filter_map(|g| {
                modes.get(g).map(|(w, c)| SlotCount {
                    slot: g.to_string(),
                    worked: *w,
                    confirmed: *c,
                })
            })
            .collect(),
        latest,
        items,
    }
}

fn slot_counts(bands: BTreeMap<String, (usize, usize)>) -> Vec<SlotCount> {
    let mut out: Vec<SlotCount> = bands
        .into_iter()
        .map(|(slot, (worked, confirmed))| SlotCount {
            slot,
            worked,
            confirmed,
        })
        .collect();
    out.sort_by_key(|s| band_rank(&s.slot));
    out
}

/// DXCC Challenge: each entity counts once per band, 160 to 6 m.
fn challenge(kept: &[&Mark], entities: &[EntityName]) -> AwardProgress {
    let mut slots: BTreeMap<(String, String), bool> = BTreeMap::new();
    for m in kept {
        let (Some(e), Some(b)) = (&m.entity, &m.band) else {
            continue;
        };
        let b = b.to_ascii_lowercase();
        if CHALLENGE_BANDS.contains(&b.as_str()) {
            *slots.entry((e.clone(), b)).or_default() |= m.confirmed;
        }
    }
    let mut bands: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for ((_, b), c) in &slots {
        let e = bands.entry(b.clone()).or_default();
        e.0 += 1;
        e.1 += usize::from(*c);
    }
    let target = (!entities.is_empty()).then(|| entities.len() * CHALLENGE_BANDS.len());
    let worked = slots.len();
    let confirmed = slots.values().filter(|c| **c).count();
    let (next_milestone, milestone_reached) =
        milestone(ProgressAward::Challenge, target, confirmed);
    AwardProgress {
        award: ProgressAward::Challenge,
        name: ProgressAward::Challenge.name().to_owned(),
        target,
        worked,
        confirmed,
        next_milestone,
        milestone_reached,
        bands: slot_counts(bands),
        modes: Vec::new(),
        latest: Vec::new(),
        items: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(call: &str, entity: &str, band: &str, mode: &str, confirmed: bool) -> Mark {
        Mark {
            call: call.into(),
            date: "2026-12-01".into(),
            time: "10:00:00".into(),
            band: Some(band.into()),
            mode: mode.into(),
            confirmed,
            entity: Some(entity.into()),
            cq: Some(32),
            itu: Some(60),
            continent: Some("OC".into()),
            prefix: Some("ZL3".into()),
            ..Mark::default()
        }
    }

    fn names() -> Vec<EntityName> {
        ["ZL", "VK", "JA"]
            .iter()
            .zip(["New Zealand", "Australia", "Japan"])
            .map(|(p, n)| EntityName {
                prefix: p.to_string(),
                name: n.to_string(),
            })
            .collect()
    }

    #[test]
    fn dxcc_counts_entities_and_lists_every_target() {
        let marks = vec![
            mark("ZL3AB", "ZL", "20m", "CW", false),
            mark("ZL2CD", "ZL", "40m", "FT8", true),
            mark("VK2XY", "VK", "20m", "SSB", false),
        ];
        let p = progress(
            &marks,
            ProgressAward::Dxcc,
            &MarkFilter::default(),
            &names(),
            true,
        );
        assert_eq!((p.target, p.worked, p.confirmed), (Some(3), 2, 1));
        assert_eq!(p.items.len(), 3);
        let zl = p.items.iter().find(|i| i.key == "ZL").unwrap();
        assert_eq!(zl.bands, ["40m", "20m"]);
        assert_eq!(zl.bands_confirmed, ["40m"]);
        assert_eq!(zl.modes_confirmed, ["digital"]);
        let ja = p.items.iter().find(|i| i.key == "JA").unwrap();
        assert!(!ja.worked);
        assert_eq!(
            p.bands[0],
            SlotCount {
                slot: "40m".into(),
                worked: 1,
                confirmed: 1
            }
        );
        assert_eq!(
            p.bands[1],
            SlotCount {
                slot: "20m".into(),
                worked: 2,
                confirmed: 0
            }
        );
    }

    #[test]
    fn a_summary_leaves_out_the_items() {
        let marks = vec![mark("ZL3AB", "ZL", "20m", "CW", true)];
        let p = progress(
            &marks,
            ProgressAward::Dxcc,
            &MarkFilter::default(),
            &names(),
            false,
        );
        assert!(p.items.is_empty());
        assert_eq!(p.latest[0].call, "ZL3AB");
    }

    #[test]
    fn challenge_counts_entity_band_slots_on_its_bands_only() {
        let marks = vec![
            mark("ZL3AB", "ZL", "20m", "CW", true),
            mark("ZL3AB", "ZL", "20m", "SSB", false),
            mark("ZL3AB", "ZL", "40m", "CW", false),
            mark("ZL3AB", "ZL", "2m", "FM", true),
        ];
        let p = progress(
            &marks,
            ProgressAward::Challenge,
            &MarkFilter::default(),
            &names(),
            true,
        );
        assert_eq!((p.target, p.worked, p.confirmed), (Some(30), 2, 1));
    }

    #[test]
    fn open_ended_awards_have_no_target() {
        let mut a = mark("K1ABC", "K", "20m", "SSB", true);
        a.pota = vec!["K-0001".into(), "K-0002".into()];
        let p = progress(
            &[a],
            ProgressAward::Pota,
            &MarkFilter::default(),
            &names(),
            true,
        );
        assert_eq!((p.target, p.worked, p.confirmed), (None, 2, 2));
        assert_eq!(p.next_milestone, Some(10));
    }

    #[test]
    fn was_counts_only_us_states() {
        let mut a = mark("K1ABC", "K", "20m", "SSB", true);
        a.region = Some("US-NV".into());
        let mut b = mark("VE3ABC", "VE", "20m", "SSB", true);
        b.region = Some("CA-ON".into());
        let p = progress(
            &[a, b],
            ProgressAward::Was,
            &MarkFilter::default(),
            &names(),
            true,
        );
        assert_eq!((p.target, p.worked), (Some(50), 1));
        assert_eq!(p.milestone_reached, None);
    }

    #[test]
    fn milestones_follow_the_target() {
        let (next, reached) = milestone(ProgressAward::Waz, Some(40), 40);
        assert_eq!((next, reached), (None, Some(40)));
        let (next, reached) = milestone(ProgressAward::Dxcc, Some(340), 101);
        assert_eq!((next, reached), (Some(150), Some(100)));
    }
}
