//! Awards: what a station heard or spotted would add to the log's tally.
//!
//! The awards are the standard ones operators chase: DXCC (and its band and mode slots),
//! Worked All Zones (CQ zones), ITU zones, Worked All States, grid squares, WPX prefixes,
//! and the IOTA, SOTA and POTA reference schemes. For each, a station is a *need* when the
//! log has nothing for its entity, zone, state, square, prefix or reference.
//!
//! DXCC comes first and also has an "unconfirmed" need: the entity is in the log but no QSO
//! with it is confirmed by a source the operator counts (LoTW and QSL cards, optionally
//! eQSL and QRZ), so another QSO is another chance at a confirmation.
//!
//! [`Tier`] sums a station up in one word for colouring and sorting; [`Need`] lists the
//! details shown as tags.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::dxcc::Entity;
use crate::spot::{ModeGroup, SpotStatus};

/// An award a station can count towards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Award {
    /// DXCC entities, with their band and mode slots.
    Dxcc,
    /// Worked All Zones: the 40 CQ zones.
    Waz,
    /// ITU zones (numbered 1 to 90).
    Itu,
    /// Worked All States: the 50 US states.
    Was,
    /// Four-character Maidenhead grid squares.
    Grid,
    /// WPX prefixes.
    Wpx,
    /// Islands On The Air references (`OC-036`).
    Iota,
    /// Summits On The Air references (`W6/CT-001`).
    Sota,
    /// Parks On The Air references (`K-1234`).
    Pota,
}

impl Award {
    pub const ALL: [Award; 9] = [
        Award::Dxcc,
        Award::Waz,
        Award::Itu,
        Award::Was,
        Award::Grid,
        Award::Wpx,
        Award::Iota,
        Award::Sota,
        Award::Pota,
    ];
}

/// What kind of need a station is for an award.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum NeedKind {
    /// Nothing for it in the log.
    New,
    /// DXCC only: the entity is worked, but not on this band.
    NewBand,
    /// DXCC only: the entity is worked, but not in this mode group.
    NewMode,
    /// DXCC only: the entity is worked, but no QSO with it is confirmed.
    Unconfirmed,
}

/// One thing a station would add: an award, how it is needed, and the entity, band, mode
/// group, zone, state, square, prefix or reference concerned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Need {
    pub award: Award,
    pub kind: NeedKind,
    /// What is needed, ready to show: `Japan`, `20m`, `digital`, `25` (a zone), `NV`,
    /// `PM74`, `JA3`, `AS-007`, `W6/CT-001`, `K-1234`.
    pub value: String,
}

/// A station summed up for colouring and sorting, most wanted first.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Tier {
    /// A DXCC entity never worked.
    Dxcc,
    /// A DXCC entity worked but not confirmed.
    DxccUnconfirmed,
    /// A DXCC entity new on this band or in this mode group.
    Slot,
    /// New for one of the other awards.
    Award,
    /// Nothing new for any award, but the callsign isn't in the log.
    #[default]
    NewCall,
    /// The callsign is in the log, unconfirmed.
    Worked,
    /// The callsign is in the log and confirmed.
    Confirmed,
}

/// Which confirmations count. DXCC accepts LoTW and QSL cards; eQSL, QRZ and Club Log
/// confirmations count for some awards and some operators want them counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ConfirmSources {
    pub lotw: bool,
    pub card: bool,
    pub eqsl: bool,
    pub qrz: bool,
    /// A Club Log match: the other station's Club Log log has the QSO too.
    #[serde(default)]
    pub clublog: bool,
}

impl Default for ConfirmSources {
    fn default() -> Self {
        Self {
            lotw: true,
            card: true,
            eqsl: false,
            qrz: false,
            clublog: false,
        }
    }
}

/// Which awards to look for, and which confirmations count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AwardSettings {
    /// The awards to show needs for. Empty shows none (only new call, worked, confirmed).
    pub awards: Vec<Award>,
    pub confirm: ConfirmSources,
}

impl Default for AwardSettings {
    fn default() -> Self {
        Self {
            awards: Award::ALL.to_vec(),
            confirm: ConfirmSources::default(),
        }
    }
}

impl AwardSettings {
    pub fn wants(&self, award: Award) -> bool {
        self.awards.contains(&award)
    }

    /// The settings with the award list in the standard order and without repeats.
    pub fn validated(mut self) -> Self {
        self.awards = Award::ALL
            .into_iter()
            .filter(|a| self.awards.contains(a))
            .collect();
        self
    }
}

/// The 50 states that count for WAS.
pub const US_STATES: [&str; 50] = [
    "AL", "AK", "AZ", "AR", "CA", "CO", "CT", "DE", "FL", "GA", "HI", "ID", "IL", "IN", "IA", "KS",
    "KY", "LA", "ME", "MD", "MA", "MI", "MN", "MS", "MO", "MT", "NE", "NV", "NH", "NJ", "NM", "NY",
    "NC", "ND", "OH", "OK", "OR", "PA", "RI", "SC", "SD", "TN", "TX", "UT", "VT", "VA", "WA", "WV",
    "WI", "WY",
];

/// The primary prefixes of the DXCC entities whose stations count for WAS: the United
/// States, Alaska and Hawaii.
const WAS_ENTITIES: [&str; 3] = ["K", "KL", "KH6"];

/// A WAS state for a station of `entity`, from a state field as a callbook gives it.
pub fn was_state(entity: Option<&Entity>, state: Option<&str>) -> Option<String> {
    let entity = entity?;
    if !WAS_ENTITIES.contains(&entity.prefix.as_str()) {
        return None;
    }
    let state = state?.trim().to_ascii_uppercase();
    US_STATES.contains(&state.as_str()).then_some(state)
}

/// The four-character grid square of a locator, if it is one.
pub fn grid4(locator: &str) -> Option<String> {
    let g: Vec<char> = locator.trim().chars().take(4).collect();
    let ok = g.len() == 4
        && g[..2]
            .iter()
            .all(|c| ('A'..='R').contains(&c.to_ascii_uppercase()))
        && g[2..].iter().all(char::is_ascii_digit);
    ok.then(|| g.iter().collect::<String>().to_ascii_uppercase())
}

/// Parts of a callsign after a `/` that don't change its prefix.
const PORTABLE: &[&str] = &["P", "M", "MM", "AM", "QRP", "A", "B", "LH", "R", "T"];

/// The WPX prefix of a callsign, by the CQ WPX rules: the letters and digits up to and
/// including the last digit before the suffix (`WB8IMY` is `WB8`, `9A2AA` is `9A2`); a
/// call-area suffix replaces the digit (`N8BJQ/7` is `N7`); a portable prefix stands for the
/// whole callsign, with `0` added if it has no digit (`KH6/N8BJQ` is `KH6`, `PA/N8BJQ` is
/// `PA0`); and a callsign with no digit is its first two letters and `0`.
pub fn wpx_prefix(call: &str) -> Option<String> {
    let call = call.trim().to_ascii_uppercase();
    let parts: Vec<&str> = call
        .split('/')
        .filter(|p| !p.is_empty() && !PORTABLE.contains(p))
        .collect();
    let (base, other) = match parts.as_slice() {
        [] => return None,
        [one] => (*one, None),
        [a, b, ..] => {
            // The longer part is the callsign; the shorter one says where it is.
            if b.len() == 1 && b.chars().all(|c| c.is_ascii_digit()) {
                (*a, Some(*b))
            } else if a.len() <= b.len() {
                (*b, Some(*a))
            } else {
                (*a, Some(*b))
            }
        }
    };
    if !base.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    match other {
        Some(area) if area.len() == 1 && area.chars().all(|c| c.is_ascii_digit()) => {
            let own = prefix_of(base)?;
            let letters = own.trim_end_matches(|c: char| c.is_ascii_digit());
            Some(format!("{letters}{area}"))
        }
        // Event numbers such as `A61DD/55` aren't places.
        Some(digits) if digits.chars().all(|c| c.is_ascii_digit()) => prefix_of(base),
        Some(place) if place.chars().all(|c| c.is_ascii_alphanumeric()) => {
            if place.chars().any(|c| c.is_ascii_digit()) {
                Some(place.to_owned())
            } else {
                Some(format!("{place}0"))
            }
        }
        Some(_) => None,
        None => prefix_of(base),
    }
}

/// The prefix of a callsign with no `/`.
fn prefix_of(call: &str) -> Option<String> {
    if call.is_empty() {
        return None;
    }
    // The last digit with only letters after it ends the prefix.
    let bytes = call.as_bytes();
    let suffix_start = bytes
        .iter()
        .rposition(|b| b.is_ascii_digit())
        .map(|i| i + 1);
    match suffix_start {
        // A callsign ending in a digit (`JY1`) is all prefix.
        Some(end) => Some(call[..end].to_owned()),
        None => {
            let letters: String = call.chars().take(2).collect();
            Some(format!("{letters}0"))
        }
    }
}

/// Award references found in a spot comment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Refs {
    pub iota: Option<String>,
    pub sota: Option<String>,
    pub pota: Option<String>,
}

impl Refs {
    /// Finds IOTA (`EU-005`), SOTA (`W6/CT-001`, `G/LD-003`) and POTA (`K-1234`, `VK-0123`,
    /// `US-12345`) references in free text. The first of each kind wins.
    pub fn in_text(text: &str) -> Self {
        let mut refs = Self::default();
        let upper = text.to_ascii_uppercase();
        let words = upper.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '/'));
        for word in words {
            let word = word.trim_matches(|c| c == '-' || c == '/');
            if refs.sota.is_none() && is_sota(word) {
                refs.sota = Some(word.to_owned());
            } else if refs.iota.is_none() && is_iota(word) {
                refs.iota = Some(word.to_owned());
            } else if refs.pota.is_none() && is_pota(word) {
                refs.pota = Some(word.to_owned());
            }
        }
        refs
    }

    pub fn is_empty(&self) -> bool {
        self.iota.is_none() && self.sota.is_none() && self.pota.is_none()
    }

    /// Fills in whatever this lacks from `other`.
    pub fn or(self, other: Refs) -> Refs {
        Refs {
            iota: self.iota.or(other.iota),
            sota: self.sota.or(other.sota),
            pota: self.pota.or(other.pota),
        }
    }
}

fn split_dash(word: &str) -> Option<(&str, &str)> {
    let (a, b) = word.split_once('-')?;
    (!b.contains('-')).then_some((a, b))
}

fn is_iota(word: &str) -> bool {
    let Some((cont, num)) = split_dash(word) else {
        return false;
    };
    ["AF", "AN", "AS", "EU", "NA", "OC", "SA"].contains(&cont)
        && num.len() == 3
        && num.chars().all(|c| c.is_ascii_digit())
}

fn is_sota(word: &str) -> bool {
    let Some((assoc, rest)) = word.split_once('/') else {
        return false;
    };
    let Some((region, num)) = split_dash(rest) else {
        return false;
    };
    (1..=4).contains(&assoc.len())
        && assoc.chars().all(|c| c.is_ascii_alphanumeric())
        && region.len() == 2
        && region.chars().all(|c| c.is_ascii_alphanumeric())
        && num.len() == 3
        && num.chars().all(|c| c.is_ascii_digit())
}

fn is_pota(word: &str) -> bool {
    let Some((pfx, num)) = split_dash(word) else {
        return false;
    };
    (1..=4).contains(&pfx.len())
        && pfx.chars().all(|c| c.is_ascii_alphanumeric())
        && pfx.chars().any(|c| c.is_ascii_alphabetic())
        && (4..=5).contains(&num.len())
        && num.chars().all(|c| c.is_ascii_digit())
}

/// One entry of the watch list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct WatchEntry {
    /// A callsign or prefix (`VP8` matches every callsign starting with it), or a pattern
    /// with `*` (any run of characters) and `?` (any one) that must match the whole
    /// callsign (`*/MM`, `3Y0?`).
    pub pattern: String,
    /// Why it is watched, shown with the station.
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default = "yes")]
    pub enabled: bool,
}

fn yes() -> bool {
    true
}

impl WatchEntry {
    /// The entry tidied: pattern upper-cased and trimmed, empty note dropped. `None` if the
    /// pattern is empty or has characters a callsign can't.
    pub fn validated(mut self) -> Option<Self> {
        self.pattern = self.pattern.trim().to_ascii_uppercase();
        self.note = self
            .note
            .map(|n| n.trim().to_owned())
            .filter(|n| !n.is_empty());
        let ok = !self.pattern.is_empty()
            && self.pattern.len() <= 20
            && self
                .pattern
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '*' | '?'));
        ok.then_some(self)
    }

    /// Whether a callsign matches.
    pub fn matches(&self, call: &str) -> bool {
        let call = call.trim().to_ascii_uppercase();
        if self.pattern.contains(['*', '?']) {
            glob(self.pattern.as_bytes(), call.as_bytes())
        } else {
            call.starts_with(&self.pattern)
        }
    }
}

/// `*` and `?` matching over the whole text.
fn glob(pattern: &[u8], text: &[u8]) -> bool {
    let (mut p, mut t) = (0, 0);
    let (mut star, mut mark) = (None, 0);
    while t < text.len() {
        if p < pattern.len() && (pattern[p] == b'?' || pattern[p] == text[t]) {
            p += 1;
            t += 1;
        } else if p < pattern.len() && pattern[p] == b'*' {
            star = Some(p);
            mark = t;
            p += 1;
        } else if let Some(s) = star {
            p = s + 1;
            mark += 1;
            t = mark;
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|&c| c == b'*')
}

/// The first enabled watch-list entry a callsign matches.
pub fn watched<'a>(list: &'a [WatchEntry], call: &str) -> Option<&'a WatchEntry> {
    list.iter().find(|w| w.enabled && w.matches(call))
}

/// What one logged QSO contributes to the tally.
#[derive(Debug, Clone, Default)]
pub struct Logged {
    /// The DXCC entity's primary prefix, when the entity is known and counts for DXCC.
    pub entity: Option<String>,
    pub band: Option<String>,
    pub mode: String,
    pub confirmed: bool,
    pub zones: Option<(u8, u8)>,
    pub state: Option<String>,
    pub grid: Option<String>,
    pub prefix: Option<String>,
    pub refs: Refs,
}

#[derive(Debug, Clone, Default)]
struct EntityTally {
    bands: HashSet<String>,
    groups: HashSet<ModeGroup>,
    confirmed: bool,
}

/// What the log holds, award by award.
#[derive(Debug, Clone, Default)]
pub struct Tally {
    entities: HashMap<String, EntityTally>,
    cq: HashSet<u8>,
    itu: HashSet<u8>,
    states: HashSet<String>,
    grids: HashSet<String>,
    prefixes: HashSet<String>,
    iota: HashSet<String>,
    sota: HashSet<String>,
    pota: HashSet<String>,
}

impl Tally {
    pub fn add(&mut self, q: Logged) {
        if let Some(entity) = q.entity {
            let e = self.entities.entry(entity).or_default();
            if let Some(band) = q.band {
                e.bands.insert(band.to_ascii_lowercase());
            }
            e.groups.insert(ModeGroup::of(&q.mode));
            e.confirmed |= q.confirmed;
        }
        if let Some((cq, itu)) = q.zones {
            self.cq.insert(cq);
            self.itu.insert(itu);
        }
        self.states.extend(q.state);
        self.grids.extend(q.grid);
        self.prefixes.extend(q.prefix);
        self.iota.extend(q.refs.iota);
        self.sota.extend(q.refs.sota);
        // POTA logs often hold several parks, comma-separated, for a "two-fer".
        if let Some(p) = q.refs.pota {
            self.pota.extend(
                p.split([',', ' '])
                    .map(|s| s.trim().to_ascii_uppercase())
                    .filter(|s| !s.is_empty()),
            );
        }
    }
}

/// A station heard or spotted, as far as it is known.
#[derive(Debug, Clone, Default)]
pub struct Candidate<'a> {
    pub call: &'a str,
    pub entity: Option<&'a Entity>,
    pub band: Option<&'a str>,
    pub mode: Option<&'a str>,
    pub zones: Option<(u8, u8)>,
    /// A WAS state (see [`was_state`]).
    pub state: Option<String>,
    pub grid: Option<String>,
    pub refs: Refs,
}

/// What a station would add to the tally, in [`Award`] order.
pub fn needs(c: &Candidate, tally: &Tally, settings: &AwardSettings) -> Vec<Need> {
    let mut out = Vec::new();
    let mut need = |award: Award, kind: NeedKind, value: String| {
        if settings.wants(award) {
            out.push(Need { award, kind, value });
        }
    };
    if let Some(entity) = c.entity.filter(|e| e.dxcc) {
        match tally.entities.get(&entity.prefix) {
            None => need(Award::Dxcc, NeedKind::New, entity.name.clone()),
            Some(e) => {
                if !e.confirmed {
                    need(Award::Dxcc, NeedKind::Unconfirmed, entity.name.clone());
                }
                if let Some(band) = c.band.map(str::to_ascii_lowercase)
                    && !e.bands.contains(&band)
                {
                    need(Award::Dxcc, NeedKind::NewBand, band);
                }
                if let Some(group) = c.mode.map(ModeGroup::of)
                    && !e.groups.contains(&group)
                {
                    need(Award::Dxcc, NeedKind::NewMode, group.name().to_owned());
                }
            }
        }
    }
    if let Some((cq, itu)) = c.zones {
        if !tally.cq.contains(&cq) {
            need(Award::Waz, NeedKind::New, cq.to_string());
        }
        if !tally.itu.contains(&itu) {
            need(Award::Itu, NeedKind::New, itu.to_string());
        }
    }
    if let Some(state) = c.state.as_ref().filter(|s| !tally.states.contains(*s)) {
        need(Award::Was, NeedKind::New, state.clone());
    }
    if let Some(grid) = c.grid.as_ref().filter(|g| !tally.grids.contains(*g)) {
        need(Award::Grid, NeedKind::New, grid.clone());
    }
    if let Some(prefix) = wpx_prefix(c.call).filter(|p| !tally.prefixes.contains(p)) {
        need(Award::Wpx, NeedKind::New, prefix);
    }
    for (award, value, set) in [
        (Award::Iota, &c.refs.iota, &tally.iota),
        (Award::Sota, &c.refs.sota, &tally.sota),
        (Award::Pota, &c.refs.pota, &tally.pota),
    ] {
        if let Some(v) = value.as_ref().filter(|v| !set.contains(*v)) {
            need(award, NeedKind::New, v.clone());
        }
    }
    out
}

/// Sums a station up: its biggest need, or else how the callsign stands in the log.
pub fn tier(needs: &[Need], status: SpotStatus) -> Tier {
    let dxcc = |kind: NeedKind| {
        needs
            .iter()
            .any(|n| n.award == Award::Dxcc && n.kind == kind)
    };
    if dxcc(NeedKind::New) {
        Tier::Dxcc
    } else if dxcc(NeedKind::Unconfirmed) {
        Tier::DxccUnconfirmed
    } else if dxcc(NeedKind::NewBand) || dxcc(NeedKind::NewMode) {
        Tier::Slot
    } else if !needs.is_empty() {
        Tier::Award
    } else {
        match status {
            SpotStatus::Worked => Tier::Worked,
            SpotStatus::Confirmed => Tier::Confirmed,
            _ => Tier::NewCall,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wpx_prefixes() {
        for (call, want) in [
            ("N8BJQ", "N8"),
            ("WB8IMY", "WB8"),
            ("9A2AA", "9A2"),
            ("JY1", "JY1"),
            ("2E0XYZ", "2E0"),
            ("LY1000A", "LY1000"),
            ("ZL1OSC", "ZL1"),
            ("RAEM", "RA0"),
            ("N8BJQ/7", "N7"),
            ("WB8IMY/4", "WB4"),
            ("KH6/N8BJQ", "KH6"),
            ("PA/N8BJQ", "PA0"),
            ("N8BJQ/PA", "PA0"),
            ("N8BJQ/P", "N8"),
            ("g4abc/mm", "G4"),
            ("A61DD/55", "A61"),
        ] {
            assert_eq!(wpx_prefix(call).as_deref(), Some(want), "{call}");
        }
        assert_eq!(wpx_prefix(""), None);
        assert_eq!(wpx_prefix("<...>"), None);
    }

    #[test]
    fn grid_squares() {
        assert_eq!(grid4("pm74ab").as_deref(), Some("PM74"));
        assert_eq!(grid4("FN42").as_deref(), Some("FN42"));
        assert_eq!(grid4("ZZ00"), None);
        assert_eq!(grid4("FN4"), None);
    }

    #[test]
    fn references_in_comments() {
        let r = Refs::in_text("POTA K-1234 CW up 2");
        assert_eq!(r.pota.as_deref(), Some("K-1234"));
        let r = Refs::in_text("sota w6/ct-001 & IOTA OC-036, pota US-12345");
        assert_eq!(r.sota.as_deref(), Some("W6/CT-001"));
        assert_eq!(r.iota.as_deref(), Some("OC-036"));
        assert_eq!(r.pota.as_deref(), Some("US-12345"));
        assert!(Refs::in_text("CQ FT8 -12 dB 1234 Hz").is_empty());
        // An IOTA reference has three digits, a park four or five.
        assert!(Refs::in_text("EU-0012").iota.is_none());
        assert!(Refs::in_text("KL7/KN-001").pota.is_none());
    }

    fn entity(prefix: &str, name: &str) -> Entity {
        Entity {
            name: name.into(),
            prefix: prefix.into(),
            adif: None,
            continent: "NA".into(),
            cq_zone: 5,
            itu_zone: 8,
            lat: 0.0,
            lon: 0.0,
            dxcc: true,
        }
    }

    #[test]
    fn was_counts_only_us_alaska_and_hawaii() {
        let k = entity("K", "United States");
        let ve = entity("VE", "Canada");
        assert_eq!(was_state(Some(&k), Some("nv")).as_deref(), Some("NV"));
        assert_eq!(was_state(Some(&k), Some("DC")), None);
        assert_eq!(was_state(Some(&ve), Some("ON")), None);
        assert_eq!(was_state(None, Some("NV")), None);
    }

    #[test]
    fn needs_and_tiers() {
        let k = entity("K", "United States");
        let mut tally = Tally::default();
        let settings = AwardSettings::default();
        let cand = Candidate {
            call: "W6XYZ",
            entity: Some(&k),
            band: Some("20m"),
            mode: Some("FT8"),
            zones: Some((3, 6)),
            state: Some("NV".into()),
            grid: Some("DM09".into()),
            refs: Refs::in_text("POTA K-1234"),
        };
        let n = needs(&cand, &tally, &settings);
        assert_eq!(n[0].kind, NeedKind::New);
        assert_eq!(n[0].value, "United States");
        // DXCC, both zones, state, square, prefix and park.
        assert_eq!(n.len(), 7);
        assert_eq!(tier(&n, SpotStatus::Atno), Tier::Dxcc);

        // Worked on 40m CW, not confirmed: unconfirmed, new band and new mode.
        tally.add(Logged {
            entity: Some("K".into()),
            band: Some("40m".into()),
            mode: "CW".into(),
            zones: Some((3, 6)),
            state: Some("NV".into()),
            grid: Some("DM09".into()),
            prefix: Some("W6".into()),
            refs: Refs::in_text("K-1234"),
            ..Default::default()
        });
        let n = needs(&cand, &tally, &settings);
        let kinds: Vec<_> = n.iter().map(|n| n.kind).collect();
        assert_eq!(
            kinds,
            [NeedKind::Unconfirmed, NeedKind::NewBand, NeedKind::NewMode]
        );
        assert_eq!(n[1].value, "20m");
        assert_eq!(n[2].value, "digital");
        assert_eq!(tier(&n, SpotStatus::NewBand), Tier::DxccUnconfirmed);

        // Confirmed on 20m digital: only band and mode slots are covered, so nothing left.
        tally.add(Logged {
            entity: Some("K".into()),
            band: Some("20m".into()),
            mode: "FT8".into(),
            confirmed: true,
            ..Default::default()
        });
        let n = needs(&cand, &tally, &settings);
        assert!(n.is_empty(), "{n:?}");
        assert_eq!(tier(&n, SpotStatus::NewCall), Tier::NewCall);
        assert_eq!(tier(&n, SpotStatus::Confirmed), Tier::Confirmed);

        // A new grid alone is an award need.
        let other = Candidate {
            grid: Some("DM08".into()),
            ..cand.clone()
        };
        let n = needs(&other, &tally, &settings);
        assert_eq!(n.len(), 1);
        assert_eq!(n[0].award, Award::Grid);
        assert_eq!(tier(&n, SpotStatus::Worked), Tier::Award);

        // Awards that are switched off aren't reported.
        let only_dxcc = AwardSettings {
            awards: vec![Award::Dxcc],
            ..Default::default()
        };
        assert!(needs(&other, &tally, &only_dxcc).is_empty());
    }

    #[test]
    fn pota_two_fers_count_each_park() {
        let mut tally = Tally::default();
        tally.add(Logged {
            refs: Refs {
                pota: Some("K-0001, K-0002".into()),
                ..Default::default()
            },
            ..Default::default()
        });
        let cand = Candidate {
            call: "N0CALL",
            refs: Refs::in_text("K-0002"),
            ..Default::default()
        };
        let n = needs(&cand, &tally, &AwardSettings::default());
        assert!(n.iter().all(|n| n.award != Award::Pota), "{n:?}");
    }

    #[test]
    fn watch_list_patterns() {
        let w = |p: &str| {
            WatchEntry {
                pattern: p.into(),
                note: None,
                enabled: true,
            }
            .validated()
            .unwrap()
        };
        assert!(w("vp8").matches("VP8LP"));
        assert!(w("VP8").matches("vp8/g4abc"));
        assert!(!w("VP8").matches("G4ABC/VP8"));
        assert!(w("*/MM").matches("G4ABC/MM"));
        assert!(!w("*/MM").matches("G4ABC/MM2"));
        assert!(w("3Y0?").matches("3Y0J"));
        assert!(!w("3Y0?").matches("3Y0JA"));
        assert!(w("*").matches("ANY"));
        assert!(
            WatchEntry {
                pattern: " G4 ABC ".into(),
                note: None,
                enabled: true
            }
            .validated()
            .is_none()
        );
        let list = [
            WatchEntry {
                enabled: false,
                ..w("K1")
            },
            WatchEntry {
                note: Some("Jim".into()),
                ..w("K1ABC")
            },
        ];
        assert_eq!(
            watched(&list, "K1ABC").and_then(|e| e.note.as_deref()),
            Some("Jim")
        );
        assert!(watched(&list, "K1XYZ").is_none());
    }

    #[test]
    fn settings_are_put_in_order() {
        let s = AwardSettings {
            awards: vec![Award::Pota, Award::Dxcc, Award::Pota],
            ..Default::default()
        }
        .validated();
        assert_eq!(s.awards, [Award::Dxcc, Award::Pota]);
    }
}
