//! DX cluster spots: parsing the text a cluster node sends, and the types the API uses.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::geo::Position;
use crate::validate;

/// Longest comment kept from a spot.
const MAX_COMMENT_CHARS: usize = 200;

/// A spot line taken apart, before it is stored.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedSpot {
    /// The reporting station, as the node gave it (may carry an SSID such as `-#` or `-2`).
    pub spotter: String,
    /// The spotted station, normalised to upper case.
    pub dx_call: String,
    /// Frequency in kHz.
    pub freq_khz: f64,
    /// Free text, with the trailing time and grid removed.
    pub comment: String,
    /// The `HHMM` from the line's `HHMMZ`, if present.
    pub time_hhmm: Option<String>,
    /// A locator given at the end of the line (some nodes add one), if present.
    pub grid: Option<String>,
    /// The date (`YYYY-MM-DD`, UTC), when the line gives one. Live `DX de` spots carry only a
    /// time; the lines a node lists in answer to `sh/dx` carry the date as well.
    pub date: Option<String>,
}

/// Parses a `DX de SPOTTER:  14074.0  DXCALL  comment  1234Z [grid]` line.
/// Returns `None` for anything that is not a usable spot.
pub fn parse_spot_line(line: &str) -> Option<ParsedSpot> {
    let line = line.trim();
    let head = line.get(..6)?;
    if !head.eq_ignore_ascii_case("DX de ") {
        return None;
    }
    let (spotter, rest) = line[6..].split_once(':')?;
    let spotter = spotter.trim().to_ascii_uppercase();
    if spotter.is_empty()
        || spotter.len() > 20
        || !spotter
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '#'))
    {
        return None;
    }

    let mut tokens: Vec<&str> = rest.split_whitespace().collect();
    if tokens.len() < 2 {
        return None;
    }
    let freq_khz: f64 = tokens[0].parse().ok()?;
    if !(1.0..=3_000_000.0).contains(&freq_khz) {
        return None;
    }
    let dx_call = validate::callsign(tokens[1]).ok()?;
    tokens.drain(..2);

    // From the end: an optional locator, then an optional `HHMMZ`.
    let mut grid = None;
    if let Some(last) = tokens.last()
        && looks_like_locator(last)
        && tokens.len() >= 2
        && parse_time_token(tokens[tokens.len() - 2]).is_some()
    {
        grid = validate::grid(last).ok();
        tokens.pop();
    }
    let mut time_hhmm = None;
    if let Some(last) = tokens.last()
        && let Some(t) = parse_time_token(last)
    {
        time_hhmm = Some(t);
        tokens.pop();
    }

    let comment: String = tokens
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_COMMENT_CHARS)
        .collect();
    Some(ParsedSpot {
        spotter,
        dx_call,
        freq_khz,
        comment,
        time_hhmm,
        grid,
        date: None,
    })
}

/// Parses a line of a node's answer to `sh/dx` (`show/dx`), the spots it already holds:
///
/// ```text
///   14074.0 F4HSR        6-Dec-2026 2121Z FT8 JN09>JN16             <F4DJG>
/// ```
///
/// DX Spider, AR-Cluster and CC Cluster all list spots this way: frequency, the spotted
/// station, the date, the time, the comment and the spotter in angle brackets. Returns `None`
/// for anything else, so it is safe to try on every line the node sends.
pub fn parse_show_dx_line(line: &str) -> Option<ParsedSpot> {
    let mut tokens: Vec<&str> = line.split_whitespace().collect();
    if tokens.len() < 5 {
        return None;
    }
    let last = tokens.pop()?;
    let spotter = last
        .strip_prefix('<')?
        .strip_suffix('>')?
        .trim()
        .to_ascii_uppercase();
    if spotter.is_empty()
        || spotter.len() > 20
        || !spotter
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '#'))
    {
        return None;
    }
    let freq_khz: f64 = tokens[0].parse().ok()?;
    if !(1.0..=3_000_000.0).contains(&freq_khz) {
        return None;
    }
    let dx_call = validate::callsign(tokens[1]).ok()?;
    let date = parse_date_token(tokens[2])?;
    let time_hhmm = parse_time_token(tokens[3])?;
    let comment: String = tokens[4..]
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_COMMENT_CHARS)
        .collect();
    Some(ParsedSpot {
        spotter,
        dx_call,
        freq_khz,
        comment,
        time_hhmm: Some(time_hhmm),
        grid: None,
        date: Some(date),
    })
}

/// `6-Dec-2026` to `"2026-12-06"`, if it is a real date.
fn parse_date_token(token: &str) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
    ];
    let mut parts = token.split('-');
    let (day, month, year) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || !(1..=2).contains(&day.len()) || year.len() != 4 {
        return None;
    }
    let day: u32 = day.parse().ok()?;
    let year: u32 = year.parse().ok()?;
    let month = MONTHS.iter().position(|m| m.eq_ignore_ascii_case(month))? as u32 + 1;
    let leap = (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400);
    let days_in_month = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    ((1..=days_in_month).contains(&day) && (1990..=2200).contains(&year))
        .then(|| format!("{year:04}-{month:02}-{day:02}"))
}

/// `1234Z` to `"1234"`, if it is a valid time of day.
fn parse_time_token(token: &str) -> Option<String> {
    let digits = token.strip_suffix(['Z', 'z'])?;
    if digits.len() != 4 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (h, m): (u32, u32) = (digits[..2].parse().ok()?, digits[2..].parse().ok()?);
    (h < 24 && m < 60).then(|| digits.to_owned())
}

/// Four or six characters in Maidenhead form (`FN31`, `FN31pr`).
fn looks_like_locator(token: &str) -> bool {
    let b = token.as_bytes();
    (b.len() == 4 || b.len() == 6)
        && b[0].to_ascii_uppercase().is_ascii_uppercase()
        && (b'A'..=b'R').contains(&b[0].to_ascii_uppercase())
        && (b'A'..=b'R').contains(&b[1].to_ascii_uppercase())
        && b[2].is_ascii_digit()
        && b[3].is_ascii_digit()
        && (b.len() == 4
            || ((b'A'..=b'X').contains(&b[4].to_ascii_uppercase())
                && (b'A'..=b'X').contains(&b[5].to_ascii_uppercase())))
}

/// Amateur band edges in kHz, from the ITU allocations in common use, as `(ADIF band name,
/// lower edge, upper edge)`, long wavelength first.
pub const BANDS: &[(&str, f64, f64)] = &[
    ("2190m", 135.7, 137.8),
    ("630m", 472.0, 479.0),
    ("160m", 1800.0, 2000.0),
    ("80m", 3500.0, 4000.0),
    ("60m", 5060.0, 5450.0),
    ("40m", 7000.0, 7300.0),
    ("30m", 10100.0, 10150.0),
    ("20m", 14000.0, 14350.0),
    ("17m", 18068.0, 18168.0),
    ("15m", 21000.0, 21450.0),
    ("12m", 24890.0, 24990.0),
    ("10m", 28000.0, 29700.0),
    ("6m", 50000.0, 54000.0),
    ("4m", 70000.0, 70500.0),
    ("2m", 144000.0, 148000.0),
    ("1.25m", 222000.0, 225000.0),
    ("70cm", 420000.0, 450000.0),
    ("33cm", 902000.0, 928000.0),
    ("23cm", 1_240_000.0, 1_300_000.0),
];

/// The band a frequency falls in, as an ADIF band name.
/// Whether a spotted callsign could be a real one. Skimmers sometimes run two signals
/// together or mishear a character (`K9MAN8II`); a call like that can't be issued. The station's
/// own callsign is the longest part with a digit (`KH0/KC0W`, `W1AW/7`): a prefix of one or two
/// characters (`K`, `VK`, `3D`, `A6`, `9M`), one to four digits, then one to five letters, and
/// nothing after them.
pub fn plausible_callsign(call: &str) -> bool {
    let call = call.trim().to_ascii_uppercase();
    if call.is_empty()
        || call.len() > 20
        || !call.chars().all(|c| c.is_ascii_alphanumeric() || c == '/')
    {
        return false;
    }
    let Some(base) = call
        .split('/')
        .filter(|p| {
            p.chars().any(|c| c.is_ascii_digit()) && p.chars().any(|c| c.is_ascii_alphabetic())
        })
        .max_by_key(|p| p.len())
    else {
        return false;
    };
    let b = base.as_bytes();
    // The prefix: a letter, two letters, a digit and a letter or two, or a letter and a digit
    // (with an optional letter, as in `A61`, `E51`).
    let prefixes: &[usize] = &[1, 2, 3];
    prefixes.iter().any(|&n| {
        if n >= b.len() {
            return false;
        }
        let (prefix, rest) = b.split_at(n);
        let prefix_ok = match prefix {
            [a] => a.is_ascii_alphabetic(),
            [a, c] => {
                (a.is_ascii_alphanumeric() && c.is_ascii_alphabetic())
                    || (a.is_ascii_alphabetic() && c.is_ascii_digit())
            }
            [a, c, d] => {
                (a.is_ascii_digit() && c.is_ascii_alphabetic() && d.is_ascii_alphabetic())
                    || (a.is_ascii_alphabetic() && c.is_ascii_digit() && d.is_ascii_alphabetic())
            }
            _ => false,
        };
        if !prefix_ok {
            return false;
        }
        let digits = rest.iter().take_while(|c| c.is_ascii_digit()).count();
        let letters = &rest[digits..];
        (1..=4).contains(&digits)
            && (1..=5).contains(&letters.len())
            && letters.iter().all(u8::is_ascii_alphabetic)
    })
}

pub fn band_for_khz(khz: f64) -> Option<&'static str> {
    BANDS
        .iter()
        .find(|(_, lo, hi)| (*lo..=*hi).contains(&khz))
        .map(|(name, _, _)| *name)
}

/// Dial frequencies (kHz) where FT8 and FT4 are by convention found; the signal sits up to
/// 3 kHz above.
const FT8_DIALS: &[f64] = &[
    1840.0, 3573.0, 5357.0, 7074.0, 10136.0, 14074.0, 18100.0, 21074.0, 24915.0, 28074.0, 50313.0,
    144174.0,
];
const FT4_DIALS: &[f64] = &[
    3575.0, 7047.5, 10140.0, 14080.0, 18104.0, 21140.0, 24919.0, 28180.0, 50318.0,
];

/// Words in a comment that name a mode, with the mode they mean.
const MODE_WORDS: &[(&str, &str)] = &[
    ("FT8", "FT8"),
    ("FT4", "FT4"),
    ("FT2", "FT2"),
    ("MSK144", "MSK144"),
    ("JT65", "JT65"),
    ("JT9", "JT9"),
    ("JS8", "JS8"),
    ("Q65", "Q65"),
    ("PSK31", "PSK31"),
    ("PSK63", "PSK63"),
    ("PSK", "PSK31"),
    ("RTTY", "RTTY"),
    ("CW", "CW"),
    ("SSB", "SSB"),
    ("USB", "SSB"),
    ("LSB", "SSB"),
    ("FM", "FM"),
    ("AM", "AM"),
    ("SSTV", "SSTV"),
    ("OLIVIA", "OLIVIA"),
];

/// Works out the mode of a spot from its comment, falling back to the FT8/FT4 calling
/// frequencies. Returns `None` when it can't tell, which is common: many spots say nothing.
pub fn infer_mode(comment: &str, freq_khz: f64) -> Option<String> {
    let upper = comment.to_ascii_uppercase();
    for word in upper.split(|c: char| !c.is_ascii_alphanumeric()) {
        if let Some((_, mode)) = MODE_WORDS.iter().find(|(w, _)| *w == word) {
            return Some((*mode).to_owned());
        }
    }
    let near = |dials: &[f64]| dials.iter().any(|d| (*d..=*d + 3.0).contains(&freq_khz));
    if near(FT8_DIALS) {
        Some("FT8".to_owned())
    } else if near(FT4_DIALS) {
        Some("FT4".to_owned())
    } else {
        None
    }
}

/// Whether the QSO log already holds the spotted station.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Worked {
    /// Worked on any band or mode.
    pub before: bool,
    /// Worked on this band.
    pub on_band: bool,
    /// Worked on this band and mode.
    pub on_band_mode: bool,
}

/// Where a spotted station stands against the log, in the terms hunters use. The first of
/// these that applies wins, so the list runs from most to least interesting.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SpotStatus {
    /// All-time new one: an entity never worked on any band or mode.
    Atno,
    /// The entity is worked, but not on this band.
    NewBand,
    /// The entity is worked, but not in this mode group (CW, phone or digital).
    NewMode,
    /// The entity is worked in this band and mode, but this station never was.
    #[default]
    NewCall,
    /// This station is in the log and none of its QSOs is confirmed.
    Worked,
    /// This station is in the log with at least one confirmed QSO.
    Confirmed,
}

/// The mode groups DXCC counts separately.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModeGroup {
    Cw,
    Phone,
    Digital,
}

impl ModeGroup {
    /// The group's name as shown: `CW`, `phone` or `digital`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Cw => "CW",
            Self::Phone => "phone",
            Self::Digital => "digital",
        }
    }

    /// The group an ADIF mode belongs to.
    pub fn of(mode: &str) -> Self {
        match mode.trim().to_ascii_uppercase().as_str() {
            "CW" => Self::Cw,
            "SSB" | "USB" | "LSB" | "AM" | "FM" => Self::Phone,
            _ => Self::Digital,
        }
    }
}

/// What the log already holds about a spotted station, for [`classify`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Seen {
    /// The station belongs to a DXCC entity we could identify (not just a callsign).
    pub dxcc_entity: bool,
    /// The entity (or, with no entity data, the callsign) is in the log at all.
    pub entity_worked: bool,
    pub entity_on_band: bool,
    /// The spot has a known mode.
    pub mode_known: bool,
    pub entity_in_mode: bool,
    pub call_worked: bool,
    pub call_confirmed: bool,
}

/// Works out a spot's [`SpotStatus`].
pub fn classify(s: Seen) -> SpotStatus {
    if !s.entity_worked {
        return if s.dxcc_entity {
            SpotStatus::Atno
        } else {
            SpotStatus::NewCall
        };
    }
    if !s.entity_on_band {
        SpotStatus::NewBand
    } else if s.mode_known && !s.entity_in_mode {
        SpotStatus::NewMode
    } else if !s.call_worked {
        SpotStatus::NewCall
    } else if s.call_confirmed {
        SpotStatus::Confirmed
    } else {
        SpotStatus::Worked
    }
}

/// A stored spot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Spot {
    pub id: i64,
    /// Where the spot came from: `cluster`, later `wsjtx` or `manual`.
    pub source: String,
    /// The reporting station; absent for decodes made locally.
    pub spotter: Option<String>,
    pub dx_call: String,
    pub freq_khz: f64,
    pub band: Option<String>,
    pub mode: Option<String>,
    pub comment: Option<String>,
    /// The spotter's locator, when the node adds it to the end of the spot line. It is not
    /// the spotted station's.
    pub spotter_grid: Option<String>,
    /// When the spot was made, ISO 8601 UTC.
    pub spot_time: String,
    /// When the server received it, ISO 8601 UTC.
    pub received_at: String,
    /// Computed from the log when the spot is read; not stored.
    pub worked: Worked,
    /// Where the station stands against the log. Computed, not stored.
    pub status: SpotStatus,
    /// Why the callsign may be a misread rather than a real station: `not_a_callsign` (it
    /// can't be one), or `one_skimmer` (only one skimmer has heard it, and it would be a new
    /// country). A suspect spot's tier is lowered to *new call*, so it neither sounds nor sorts
    /// as needed; its needs are still listed. Computed, not stored.
    #[serde(default)]
    pub suspect: Option<String>,
    /// What the station would add for each award, most wanted first. Computed, not stored.
    #[serde(default)]
    pub needs: Vec<crate::awards::Need>,
    /// The station summed up for colouring and sorting. Computed, not stored.
    #[serde(default)]
    pub tier: crate::awards::Tier,
    /// When the station is on the watch list: the entry's note, or its pattern.
    #[serde(default)]
    pub watch: Option<String>,
    /// The DXCC entity, once `cty.dat` is loaded. Computed, not stored.
    pub country: Option<String>,
    /// Where the spotted station is: the middle of its DXCC entity once `cty.dat` is loaded.
    /// Computed, not stored.
    pub position: Option<Position>,
}

/// A list of spots, newest first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct SpotList {
    pub spots: Vec<Spot>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plausible_callsigns() {
        for call in [
            "K9MAN",
            "W1AW",
            "3D2AG",
            "A61DD",
            "E51DWC",
            "9M2AX",
            "VK6ABC",
            "2E0XYZ",
            "XQ3SK",
            "4U1UN",
            "R1FJ",
            "BV9P",
            "KH0/KC0W",
            "W1AW/7",
            "VP8/G4ABC",
            "G4ABC/P",
            "TM100FR",
            "GB13COL",
            "8J1RL",
            "OH2BH",
            "T88XX",
            "HB0/DL1ABC/P",
            "ZL1OSC",
        ] {
            assert!(plausible_callsign(call), "{call} should pass");
        }
        for call in [
            "K9MAN8II",
            "DL1ABCDEF",
            "QRZ",
            "CQ",
            "12345",
            "K9",
            "AB1CD2",
            "W1AW-#",
            "",
        ] {
            assert!(!plausible_callsign(call), "{call} should fail");
        }
    }

    #[test]
    fn parses_a_typical_spot() {
        let s = parse_spot_line(
            "DX de KM3T:     14074.0  JA1XYZ       CQ FT8                       0123Z",
        )
        .unwrap();
        assert_eq!(s.spotter, "KM3T");
        assert_eq!(s.dx_call, "JA1XYZ");
        assert_eq!(s.freq_khz, 14074.0);
        assert_eq!(s.comment, "CQ FT8");
        assert_eq!(s.time_hhmm.as_deref(), Some("0123"));
        assert_eq!(s.grid, None);
    }

    #[test]
    fn parses_a_trailing_locator_and_skimmer_suffixes() {
        let s =
            parse_spot_line("DX de W3LPL-#:  21025.1  VP8LP  25 dB 22 WPM CQ  1500Z FD54").unwrap();
        assert_eq!(s.spotter, "W3LPL-#");
        assert_eq!(s.grid.as_deref(), Some("FD54"));
        assert_eq!(s.time_hhmm.as_deref(), Some("1500"));
        assert_eq!(s.comment, "25 dB 22 WPM CQ");
    }

    #[test]
    fn a_locator_like_word_without_a_time_is_comment() {
        let s = parse_spot_line("DX de K1ABC: 7010.0 G4XYZ  nice sig FN31").unwrap();
        assert_eq!(s.grid, None);
        assert_eq!(s.time_hhmm, None);
        assert_eq!(s.comment, "nice sig FN31");
    }

    #[test]
    fn spots_without_a_comment_or_time_still_parse() {
        let s = parse_spot_line("DX de K1ABC: 7010.0 G4XYZ").unwrap();
        assert_eq!(s.comment, "");
        assert_eq!(s.time_hhmm, None);
    }

    #[test]
    fn rejects_lines_that_are_not_spots() {
        for line in [
            "",
            "WWV de VE7CC <19>: SFI=150, A=7, K=2",
            "Hello Chris, welcome",
            "DX de K1ABC: notafreq G4XYZ",
            "DX de K1ABC: 14074.0 !!!",
            "DX de K1ABC: 0.1 G4XYZ",
            "DX de : 14074.0 G4XYZ",
            "DX de K1ABC 14074.0 G4XYZ",
            "DX de",
        ] {
            assert_eq!(parse_spot_line(line), None, "{line:?}");
        }
    }

    #[test]
    fn parses_the_lines_a_node_lists_for_sh_dx() {
        // As DX Spider sends them.
        let s = parse_show_dx_line(
            "  14074.0 F4HSR        6-Dec-2026 2121Z FT8 JN09>JN16             <F4DJG>",
        )
        .unwrap();
        assert_eq!(s.spotter, "F4DJG");
        assert_eq!(s.dx_call, "F4HSR");
        assert_eq!(s.freq_khz, 14074.0);
        assert_eq!(s.comment, "FT8 JN09>JN16");
        assert_eq!(s.time_hhmm.as_deref(), Some("2121"));
        assert_eq!(s.date.as_deref(), Some("2026-12-06"));

        // No comment, a two-digit day, a skimmer spotter.
        let s = parse_show_dx_line("21300.0 AI7HE  16-Nov-2026 0405Z <W4MTO-#>").unwrap();
        assert_eq!(s.comment, "");
        assert_eq!(s.spotter, "W4MTO-#");
        assert_eq!(s.date.as_deref(), Some("2026-11-16"));
    }

    #[test]
    fn rejects_lines_that_are_not_sh_dx_spots() {
        for line in [
            "",
            "ZL1OSC de 9M2PJU-2  6-Dec-2026 2122Z dxspider >",
            "DX de K1ABC: 14074.0 G4XYZ FT8 1200Z",
            "14074.0 G4XYZ 6-Dec-2026 2121Z FT8 F4DJG",
            "14074.0 G4XYZ 31-Feb-2026 2121Z FT8 <F4DJG>",
            "14074.0 G4XYZ 6-Dec-2026 2575Z FT8 <F4DJG>",
            "14074.0 !!! 6-Dec-2026 2121Z FT8 <F4DJG>",
            "notafreq G4XYZ 6-Dec-2026 2121Z <F4DJG>",
            "14074.0 G4XYZ 6-Dec-2026 2121Z <>",
        ] {
            assert_eq!(parse_show_dx_line(line), None, "{line:?}");
        }
        // A live spot is not taken for a listed one, nor the other way round.
        assert!(parse_spot_line("  14074.0 F4HSR 6-Dec-2026 2121Z FT8 <F4DJG>").is_none());
    }

    #[test]
    fn an_impossible_time_is_not_taken_as_time() {
        let s = parse_spot_line("DX de K1ABC: 7010.0 G4XYZ up 2575Z").unwrap();
        assert_eq!(s.time_hhmm, None);
        assert!(s.comment.ends_with("2575Z"));
    }

    #[test]
    fn non_ascii_and_control_characters_do_not_break_parsing() {
        let s = parse_spot_line("DX de K1ABC: 7010.0 G4XYZ  caf\u{e9}\u{7} up 1200Z").unwrap();
        assert_eq!(s.comment, "caf\u{e9} up");
        assert!(parse_spot_line("DX de \u{e9}\u{e9}\u{e9}: 7010.0 G4XYZ").is_none());
    }

    #[test]
    fn bands_come_from_frequency() {
        assert_eq!(band_for_khz(14074.0), Some("20m"));
        assert_eq!(band_for_khz(7010.0), Some("40m"));
        assert_eq!(band_for_khz(144300.0), Some("2m"));
        assert_eq!(band_for_khz(5357.0), Some("60m"));
        assert_eq!(band_for_khz(15000.0), None);
    }

    #[test]
    fn modes_come_from_the_comment_then_the_calling_frequency() {
        assert_eq!(infer_mode("CQ ft8", 14074.0).as_deref(), Some("FT8"));
        assert_eq!(infer_mode("USB up 5", 14200.0).as_deref(), Some("SSB"));
        assert_eq!(infer_mode("5 dB 20 WPM", 14030.0), None);
        assert_eq!(infer_mode("", 14075.5).as_deref(), Some("FT8"));
        assert_eq!(infer_mode("", 14080.5).as_deref(), Some("FT4"));
        assert_eq!(infer_mode("", 14200.0), None);
        assert_eq!(infer_mode("CQ FT2", 14200.0).as_deref(), Some("FT2"));
        // A word that merely contains a mode name is not that mode.
        assert_eq!(infer_mode("SCWEIZ", 14200.0), None);
    }

    #[test]
    fn statuses_run_from_atno_to_confirmed() {
        let base = Seen {
            dxcc_entity: true,
            entity_worked: true,
            entity_on_band: true,
            mode_known: true,
            entity_in_mode: true,
            call_worked: true,
            call_confirmed: true,
        };
        assert_eq!(classify(base), SpotStatus::Confirmed);
        let unconfirmed = Seen {
            call_confirmed: false,
            ..base
        };
        assert_eq!(classify(unconfirmed), SpotStatus::Worked);
        assert_eq!(
            classify(Seen {
                call_worked: false,
                ..unconfirmed
            }),
            SpotStatus::NewCall
        );
        assert_eq!(
            classify(Seen {
                entity_in_mode: false,
                ..base
            }),
            SpotStatus::NewMode
        );
        // An unknown mode can't be a new mode.
        assert_eq!(
            classify(Seen {
                entity_in_mode: false,
                mode_known: false,
                ..base
            }),
            SpotStatus::Confirmed
        );
        assert_eq!(
            classify(Seen {
                entity_on_band: false,
                entity_in_mode: false,
                ..base
            }),
            SpotStatus::NewBand
        );
        assert_eq!(
            classify(Seen {
                entity_worked: false,
                ..base
            }),
            SpotStatus::Atno
        );
        // Without a DXCC entity an unseen callsign is just a new call.
        assert_eq!(
            classify(Seen {
                entity_worked: false,
                dxcc_entity: false,
                ..base
            }),
            SpotStatus::NewCall
        );
    }

    #[test]
    fn modes_group_the_way_dxcc_counts_them() {
        assert_eq!(ModeGroup::of("cw"), ModeGroup::Cw);
        assert_eq!(ModeGroup::of("SSB"), ModeGroup::Phone);
        assert_eq!(ModeGroup::of("FM"), ModeGroup::Phone);
        assert_eq!(ModeGroup::of("FT8"), ModeGroup::Digital);
        assert_eq!(ModeGroup::of("PSK31"), ModeGroup::Digital);
    }
}
