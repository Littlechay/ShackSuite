//! What the log has worked and confirmed, for shading the map and for a station's history.
//!
//! The server keeps one [`Mark`] per logged QSO, built when it builds its worked index, so
//! both questions are answered from memory: [`award_map`] gathers, for one band and mode (or
//! all of them), the entities, zones, states, squares and islands worked and those confirmed;
//! [`station_history`] gives one callsign's entity, slot by slot, and its own QSOs.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::spot::ModeGroup;

/// One logged QSO, as the map and the station history need it.
#[derive(Debug, Clone, Default)]
pub struct Mark {
    pub call: String,
    /// `YYYY-MM-DD` and `HH:MM:SS`.
    pub date: String,
    pub time: String,
    /// Lower case (`20m`).
    pub band: Option<String>,
    pub mode: String,
    pub confirmed: bool,
    /// The DXCC entity's primary prefix (WAE areas give their DXCC entity).
    pub entity: Option<String>,
    pub cq: Option<u8>,
    pub itu: Option<u8>,
    /// A first-level division with its country, as ISO 3166-2 writes it (`US-NV`, `CA-ON`).
    pub region: Option<String>,
    /// The locator, four or six characters (`RF80` or `RF80lm`).
    pub grid: Option<String>,
    pub iota: Option<String>,
    /// Where the station was: the locator's centre, else its entity's middle.
    pub lat_lon: Option<(f64, f64)>,
    /// Continent code (`OC`), as logged or from the entity.
    pub continent: Option<String>,
    /// The WPX prefix (`ZL3`).
    pub prefix: Option<String>,
    /// POTA references; one QSO can count for several parks.
    pub pota: Vec<String>,
    /// SOTA reference.
    pub sota: Option<String>,
}

impl Mark {
    fn group(&self) -> ModeGroup {
        ModeGroup::of(&self.mode)
    }
}

/// A locator cut to six characters at most, as `RF80lm` (or `RF80`), or `None` if it isn't
/// one.
pub fn grid6(locator: &str) -> Option<String> {
    let g: Vec<char> = locator.trim().chars().collect();
    let field = |c: &char| ('A'..='R').contains(&c.to_ascii_uppercase());
    let sub = |c: &char| ('A'..='X').contains(&c.to_ascii_uppercase());
    if g.len() < 4 || !g[..2].iter().all(field) || !g[2..4].iter().all(char::is_ascii_digit) {
        return None;
    }
    let mut out: String = g[..4].iter().collect::<String>().to_ascii_uppercase();
    if g.len() >= 6 && g[4..6].iter().all(sub) {
        out.extend(g[4..6].iter().map(char::to_ascii_lowercase));
    }
    Some(out)
}

/// The ISO 3166-1 code of the entities whose states or provinces are counted, by DXCC
/// primary prefix, and so the ISO 3166-2 key of a QSO's ADIF `STATE`. ADIF uses the same
/// codes as ISO for these: US states (and Alaska and Hawaii), Canadian provinces, Australian
/// states and Japanese prefectures.
pub fn region_key(entity_prefix: &str, state: &str) -> Option<String> {
    let country = match entity_prefix.to_ascii_uppercase().as_str() {
        "K" | "KL" | "KH6" => "US",
        "VE" => "CA",
        "VK" => "AU",
        "JA" => "JP",
        _ => return None,
    };
    let state = state.trim().to_ascii_uppercase();
    let ok =
        !state.is_empty() && state.len() <= 3 && state.chars().all(|c| c.is_ascii_alphanumeric());
    ok.then(|| format!("{country}-{state}"))
}

/// Which QSOs count: one band or all, one mode group or exact mode, or all.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct MarkFilter {
    pub band: Option<String>,
    /// `cw`, `phone` or `digital` for a group, otherwise a mode as logged (`FT8`).
    pub mode: Option<String>,
}

impl MarkFilter {
    pub(crate) fn keeps(&self, m: &Mark) -> bool {
        if let Some(band) = self.band.as_deref().filter(|b| !b.is_empty())
            && !m
                .band
                .as_deref()
                .is_some_and(|b| b.eq_ignore_ascii_case(band))
        {
            return false;
        }
        match self
            .mode
            .as_deref()
            .map(str::trim)
            .filter(|m| !m.is_empty())
        {
            None => true,
            Some(w) => match w.to_ascii_lowercase().as_str() {
                "cw" => m.group() == ModeGroup::Cw,
                "phone" => m.group() == ModeGroup::Phone,
                "digital" | "data" => m.group() == ModeGroup::Digital,
                _ => m.mode.eq_ignore_ascii_case(w),
            },
        }
    }
}

/// What has been worked of one kind, and which of those are confirmed. Sorted.
#[derive(Debug, Clone, Default, PartialEq, Serialize, ToSchema)]
pub struct WorkedSet {
    pub worked: Vec<String>,
    /// A subset of `worked`.
    pub confirmed: Vec<String>,
}

#[derive(Default)]
struct Gather(BTreeMap<String, bool>);

impl Gather {
    fn add(&mut self, key: String, confirmed: bool) {
        *self.0.entry(key).or_default() |= confirmed;
    }
    fn done(self) -> WorkedSet {
        let confirmed = self
            .0
            .iter()
            .filter(|(_, c)| **c)
            .map(|(k, _)| k.clone())
            .collect();
        WorkedSet {
            worked: self.0.into_keys().collect(),
            confirmed,
        }
    }
}

/// An island group worked, placed where the first QSO with it was.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct IslandMark {
    pub reference: String,
    pub lat: f64,
    pub lon: f64,
    pub confirmed: bool,
}

/// Everything worked and confirmed on one band and mode (or all), for shading the map.
#[derive(Debug, Clone, Default, PartialEq, Serialize, ToSchema)]
pub struct AwardMap {
    /// QSOs counted.
    pub qsos: usize,
    /// DXCC entities, by primary prefix.
    pub entities: WorkedSet,
    pub cq_zones: WorkedSet,
    pub itu_zones: WorkedSet,
    /// States, provinces and prefectures, as ISO 3166-2 (`US-NV`).
    pub regions: WorkedSet,
    /// Four-character squares (`RF80`), counting six-character locators by their square.
    pub squares: WorkedSet,
    /// Six-character subsquares (`RF80lm`), only from QSOs logged with one.
    pub subsquares: WorkedSet,
    pub islands: Vec<IslandMark>,
}

/// Gathers the map's sets from the QSOs the filter keeps.
pub fn award_map(marks: &[Mark], filter: &MarkFilter) -> AwardMap {
    let (mut entities, mut cq, mut itu, mut regions, mut squares, mut subs) = (
        Gather::default(),
        Gather::default(),
        Gather::default(),
        Gather::default(),
        Gather::default(),
        Gather::default(),
    );
    let mut islands: BTreeMap<String, IslandMark> = BTreeMap::new();
    let mut qsos = 0;
    for m in marks.iter().filter(|m| filter.keeps(m)) {
        qsos += 1;
        let c = m.confirmed;
        if let Some(e) = &m.entity {
            entities.add(e.clone(), c);
        }
        if let Some(z) = m.cq {
            cq.add(z.to_string(), c);
        }
        if let Some(z) = m.itu {
            itu.add(z.to_string(), c);
        }
        if let Some(r) = &m.region {
            regions.add(r.clone(), c);
        }
        if let Some(g) = &m.grid {
            squares.add(g[..4].to_owned(), c);
            if g.len() == 6 {
                subs.add(g.clone(), c);
            }
        }
        if let (Some(reference), Some((lat, lon))) = (&m.iota, m.lat_lon) {
            islands
                .entry(reference.clone())
                .and_modify(|i| i.confirmed |= c)
                .or_insert(IslandMark {
                    reference: reference.clone(),
                    lat,
                    lon,
                    confirmed: c,
                });
        }
    }
    AwardMap {
        qsos,
        entities: entities.done(),
        cq_zones: cq.done(),
        itu_zones: itu.done(),
        regions: regions.done(),
        squares: squares.done(),
        subsquares: subs.done(),
        islands: islands.into_values().collect(),
    }
}

/// Worked, and whether confirmed, for one band and mode group of an entity.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SlotState {
    #[default]
    None,
    Worked,
    Confirmed,
}

impl SlotState {
    fn with(self, confirmed: bool) -> Self {
        if confirmed || self == Self::Confirmed {
            Self::Confirmed
        } else {
            Self::Worked
        }
    }
}

/// One band's row of an entity's slots.
#[derive(Debug, Clone, Default, PartialEq, Serialize, ToSchema)]
pub struct BandSlots {
    pub band: String,
    pub cw: SlotState,
    pub phone: SlotState,
    pub digital: SlotState,
}

/// A QSO with the station itself.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct PastQso {
    pub date: String,
    pub time: String,
    pub band: Option<String>,
    pub mode: String,
    pub confirmed: bool,
}

/// What the log holds for a callsign and its entity.
#[derive(Debug, Clone, Default, PartialEq, Serialize, ToSchema)]
pub struct StationHistory {
    /// QSOs with the entity, all bands and modes.
    pub entity_qsos: usize,
    /// The entity's slots, on the usual HF bands and 6 m, and any other band worked.
    pub slots: Vec<BandSlots>,
    /// QSOs with the callsign itself (any suffix like `/P` counts as another station), newest
    /// first, at most ten.
    pub qsos: Vec<PastQso>,
    /// How many QSOs there are with the callsign, of which `qsos` shows the newest.
    pub call_qsos: usize,
}

/// The bands always shown in a station's slots, in order.
pub const SLOT_BANDS: &[&str] = &[
    "160m", "80m", "60m", "40m", "30m", "20m", "17m", "15m", "12m", "10m", "6m",
];

fn band_order(band: &str) -> usize {
    const ALL: &[&str] = &[
        "2190m", "630m", "560m", "160m", "80m", "60m", "40m", "30m", "20m", "17m", "15m", "12m",
        "10m", "8m", "6m", "5m", "4m", "2m", "1.25m", "70cm", "33cm", "23cm", "13cm", "9cm", "6cm",
        "3cm", "1.25cm", "6mm", "4mm", "2.5mm", "2mm", "1mm",
    ];
    ALL.iter().position(|b| *b == band).unwrap_or(ALL.len())
}

/// A callsign's history: `entity` is its DXCC entity's primary prefix, if known.
pub fn station_history(marks: &[Mark], call: &str, entity: Option<&str>) -> StationHistory {
    let mut slots: BTreeMap<String, BandSlots> = SLOT_BANDS
        .iter()
        .map(|b| {
            (
                (*b).to_owned(),
                BandSlots {
                    band: (*b).to_owned(),
                    ..Default::default()
                },
            )
        })
        .collect();
    let mut entity_qsos = 0;
    let mut own: Vec<&Mark> = Vec::new();
    for m in marks {
        if m.call.eq_ignore_ascii_case(call) {
            own.push(m);
        }
        let same = matches!((entity, m.entity.as_deref()), (Some(a), Some(b)) if a == b);
        if !same {
            continue;
        }
        entity_qsos += 1;
        let Some(band) = m.band.as_deref() else {
            continue;
        };
        let row = slots.entry(band.to_owned()).or_insert_with(|| BandSlots {
            band: band.to_owned(),
            ..Default::default()
        });
        let cell = match m.group() {
            ModeGroup::Cw => &mut row.cw,
            ModeGroup::Phone => &mut row.phone,
            ModeGroup::Digital => &mut row.digital,
        };
        *cell = cell.with(m.confirmed);
    }
    let mut slots: Vec<BandSlots> = slots.into_values().collect();
    slots.sort_by_key(|s| band_order(&s.band));
    own.sort_by(|a, b| (&b.date, &b.time).cmp(&(&a.date, &a.time)));
    StationHistory {
        entity_qsos,
        slots: if entity.is_some() { slots } else { Vec::new() },
        call_qsos: own.len(),
        qsos: own
            .iter()
            .take(10)
            .map(|m| PastQso {
                date: m.date.clone(),
                time: m.time.clone(),
                band: m.band.clone(),
                mode: m.mode.clone(),
                confirmed: m.confirmed,
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(call: &str, band: &str, mode: &str, confirmed: bool) -> Mark {
        Mark {
            call: call.into(),
            date: "2026-12-01".into(),
            time: "10:00:00".into(),
            band: Some(band.into()),
            mode: mode.into(),
            confirmed,
            entity: Some("K".into()),
            cq: Some(5),
            itu: Some(8),
            region: region_key("K", "nv"),
            grid: grid6("dm09AB"),
            iota: None,
            lat_lon: Some((39.0, -119.0)),
            ..Mark::default()
        }
    }

    #[test]
    fn locators_and_regions() {
        assert_eq!(grid6("rf80lm").as_deref(), Some("RF80lm"));
        assert_eq!(grid6("RF80").as_deref(), Some("RF80"));
        assert_eq!(grid6("RF80l").as_deref(), Some("RF80"));
        assert_eq!(grid6("RF80lm22").as_deref(), Some("RF80lm"));
        assert_eq!(grid6("RF8"), None);
        assert_eq!(grid6("ZZ00"), None);
        assert_eq!(region_key("K", "nv").as_deref(), Some("US-NV"));
        assert_eq!(region_key("KL", "AK").as_deref(), Some("US-AK"));
        assert_eq!(region_key("VE", "ON").as_deref(), Some("CA-ON"));
        assert_eq!(region_key("VK", "NSW").as_deref(), Some("AU-NSW"));
        assert_eq!(region_key("JA", "13").as_deref(), Some("JP-13"));
        assert_eq!(region_key("G", "ENG"), None);
        assert_eq!(region_key("K", ""), None);
    }

    #[test]
    fn the_map_counts_what_the_filter_keeps() {
        let mut ja = mark("JA1ABC", "40m", "CW", true);
        ja.entity = Some("JA".into());
        ja.region = region_key("JA", "13");
        ja.grid = grid6("PM95");
        ja.iota = Some("AS-007".into());
        let marks = vec![
            mark("W1AW", "20m", "FT8", false),
            mark("K6XYZ", "20m", "SSB", true),
            ja,
        ];
        let all = award_map(&marks, &MarkFilter::default());
        assert_eq!(all.qsos, 3);
        assert_eq!(all.entities.worked, ["JA", "K"]);
        assert_eq!(all.entities.confirmed, ["JA", "K"]);
        assert_eq!(all.regions.worked, ["JP-13", "US-NV"]);
        assert_eq!(all.squares.worked, ["DM09", "PM95"]);
        assert_eq!(all.subsquares.worked, ["DM09ab"]);
        assert_eq!(all.islands.len(), 1);
        assert!(all.islands[0].confirmed);

        let digital = award_map(
            &marks,
            &MarkFilter {
                band: None,
                mode: Some("digital".into()),
            },
        );
        assert_eq!(digital.qsos, 1);
        assert_eq!(digital.entities.worked, ["K"]);
        assert!(digital.entities.confirmed.is_empty());

        let on40 = award_map(
            &marks,
            &MarkFilter {
                band: Some("40M".into()),
                mode: None,
            },
        );
        assert_eq!(on40.entities.worked, ["JA"]);
        let ft8 = award_map(
            &marks,
            &MarkFilter {
                band: Some("20m".into()),
                mode: Some("ft8".into()),
            },
        );
        assert_eq!(ft8.qsos, 1);
    }

    #[test]
    fn a_station_history_has_slots_and_own_qsos() {
        let mut later = mark("W1AW", "20m", "CW", true);
        later.date = "2026-12-03".into();
        let marks = vec![
            mark("W1AW", "20m", "FT8", false),
            later,
            mark("K6XYZ", "2m", "FM", false),
            mark("W1AW/P", "40m", "SSB", false),
        ];
        let h = station_history(&marks, "w1aw", Some("K"));
        assert_eq!(h.entity_qsos, 4);
        assert_eq!(h.call_qsos, 2);
        assert_eq!(h.qsos[0].date, "2026-12-03");
        let row = |b: &str| h.slots.iter().find(|s| s.band == b).unwrap().clone();
        assert_eq!(row("20m").cw, SlotState::Confirmed);
        assert_eq!(row("20m").digital, SlotState::Worked);
        assert_eq!(row("20m").phone, SlotState::None);
        assert_eq!(row("40m").phone, SlotState::Worked);
        // 2m isn't one of the usual bands, but was worked, so it is shown, after 6m.
        assert_eq!(h.slots.last().unwrap().band, "2m");
        assert_eq!(h.slots.len(), SLOT_BANDS.len() + 1);
        assert!(station_history(&marks, "W1AW", None).slots.is_empty());
    }
}
