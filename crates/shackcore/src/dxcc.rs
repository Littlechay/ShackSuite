//! DXCC entity lookup from the Country Files (`cty.dat`, including Big CTY) format.
//!
//! A callsign is matched, in order, against exact entries (`=G4ABC`), then the longest
//! matching prefix. Portable forms such as `VP8/G4ABC` and `G4ABC/P` are understood.
//!
//! Both the `cty.dat` and `cty.csv` layouts are read. Only `cty.csv` carries the ADIF DXCC
//! number, so the primary prefix is what identifies an entity here.

use std::collections::HashMap;

use serde::Serialize;
use utoipa::ToSchema;

/// A DXCC entity (or, for Country Files entries marked `*`, a WAE-only area).
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Entity {
    pub name: String,
    /// The entity's primary prefix, which identifies it (for example `ZL`).
    pub prefix: String,
    /// The ADIF DXCC entity number. Only the `cty.csv` format carries it.
    pub adif: Option<u16>,
    pub continent: String,
    pub cq_zone: u8,
    pub itu_zone: u8,
    pub lat: f64,
    /// Degrees east (Country Files give degrees west; this is converted).
    pub lon: f64,
    /// False for WAE-only areas, which do not count towards DXCC.
    pub dxcc: bool,
}

/// A parsed Country Files table.
#[derive(Debug, Clone, Default)]
pub struct DxccTable {
    entities: Vec<Entity>,
    /// For each WAE-only area, the index of the DXCC entity it belongs to.
    parents: Vec<Option<usize>>,
    prefixes: HashMap<String, Hit>,
    exact: HashMap<String, Hit>,
}

/// A prefix or exact callsign entry: its entity, and the CQ and ITU zones when the entry
/// overrides the entity's own (`(5)[8]`), as Country Files do for parts of large countries.
#[derive(Debug, Clone, Copy)]
struct Hit {
    index: usize,
    cq: Option<u8>,
    itu: Option<u8>,
}

/// The DXCC entity of each WAE-only area in Big CTY, by primary prefix, for `cty.dat`
/// (which, unlike `cty.csv`, has no entity numbers to match them by).
const WAE_PARENTS: &[(&str, &str)] = &[
    ("4U1V", "OE"),
    ("GM/s", "GM"),
    ("IG9", "I"),
    ("IT9", "I"),
    ("JW/b", "JW"),
    ("TA1", "TA"),
];

/// Parts of a portable callsign that don't say where the station is.
const SUFFIXES: &[&str] = &["P", "M", "MM", "AM", "QRP", "A", "B", "T", "LH", "R"];

impl DxccTable {
    /// Parses `cty.dat` or `cty.csv` text. Fails if it holds no entities.
    pub fn parse(text: &str) -> Result<Self, String> {
        let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
        let table = if first.matches(':').count() >= 7 {
            Self::parse_dat(text)?
        } else if first.splitn(10, ',').count() == 10 {
            Self::parse_csv(text)?
        } else {
            Self::default()
        };
        if table.entities.is_empty() {
            return Err("no entities found: is this a cty.dat or cty.csv file?".into());
        }
        let mut table = table;
        table.link_parents();
        Ok(table)
    }

    /// Finds the DXCC entity each WAE-only area belongs to: by ADIF number when the file
    /// carries one (`cty.csv`), otherwise from [`WAE_PARENTS`].
    fn link_parents(&mut self) {
        self.parents = self
            .entities
            .iter()
            .map(|e| {
                if e.dxcc {
                    return None;
                }
                let by_number = e.adif.and_then(|n| {
                    self.entities
                        .iter()
                        .position(|p| p.dxcc && p.adif == Some(n))
                });
                by_number.or_else(|| {
                    let parent = WAE_PARENTS
                        .iter()
                        .find(|(wae, _)| wae.eq_ignore_ascii_case(&e.prefix))?
                        .1;
                    self.entities
                        .iter()
                        .position(|p| p.dxcc && p.prefix.eq_ignore_ascii_case(parent))
                })
            })
            .collect();
    }

    /// The DXCC entity a callsign counts for. The same as [`DxccTable::lookup`], except that a
    /// WAE-only area (Sicily, Shetland, Bear Island…) gives the entity it is part of.
    pub fn dxcc_lookup(&self, call: &str) -> Option<&Entity> {
        let hit = self.hit(call)?;
        let entity = &self.entities[hit.index];
        if entity.dxcc {
            return Some(entity);
        }
        self.parents
            .get(hit.index)
            .copied()
            .flatten()
            .map(|i| &self.entities[i])
    }

    /// Every entity, in file order.
    pub fn entities(&self) -> &[Entity] {
        &self.entities
    }

    fn add_entity(&mut self, entity: Entity, prefixes: impl Iterator<Item = String>) {
        let index = self.entities.len();
        self.entities.push(entity);
        for token in prefixes {
            let token = token.trim();
            let hit = Hit {
                index,
                cq: override_in(token, '(', ')'),
                itu: override_in(token, '[', ']'),
            };
            let token = strip_overrides(token);
            if token.is_empty() {
                continue;
            }
            if let Some(call) = token.strip_prefix('=') {
                self.exact.insert(call.to_ascii_uppercase(), hit);
            } else {
                self.prefixes.insert(token.to_ascii_uppercase(), hit);
            }
        }
    }

    fn parse_csv(text: &str) -> Result<Self, String> {
        let mut table = Self::default();
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            let f: Vec<&str> = line.splitn(10, ',').map(str::trim).collect();
            if f.len() < 10 {
                return Err(format!("unexpected entity line: {}", line.trim()));
            }
            let num = |s: &str, what: &str| {
                s.parse::<f64>()
                    .map_err(|_| format!("{}: bad {what} '{s}'", f[1]))
            };
            let entity = Entity {
                name: f[1].to_owned(),
                prefix: f[0].trim_start_matches('*').to_owned(),
                adif: f[2].parse().ok(),
                continent: f[3].to_owned(),
                cq_zone: num(f[4], "CQ zone")? as u8,
                itu_zone: num(f[5], "ITU zone")? as u8,
                lat: num(f[6], "latitude")?,
                lon: -num(f[7], "longitude")?,
                dxcc: !f[0].starts_with('*'),
            };
            let list = f[9].trim_end_matches(';').to_owned();
            table.add_entity(
                entity,
                list.split_whitespace()
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
                    .into_iter(),
            );
        }
        Ok(table)
    }

    fn parse_dat(text: &str) -> Result<Self, String> {
        let mut table = Self::default();
        for block in text.split(';') {
            let block = block.trim();
            if block.is_empty() {
                continue;
            }
            let (header, body) = block.split_once('\n').unwrap_or((block, ""));
            let fields: Vec<&str> = header.split(':').map(str::trim).collect();
            if fields.len() < 8 {
                return Err(format!("unexpected entity line: {}", header.trim()));
            }
            let number = |s: &str, what: &str| {
                s.parse::<f64>()
                    .map_err(|_| format!("{}: bad {what} '{s}'", fields[0]))
            };
            let primary = fields[7];
            let entity = Entity {
                name: fields[0].to_owned(),
                prefix: primary.trim_start_matches('*').to_owned(),
                adif: None,
                continent: fields[3].to_owned(),
                cq_zone: number(fields[1], "CQ zone")? as u8,
                itu_zone: number(fields[2], "ITU zone")? as u8,
                lat: number(fields[4], "latitude")?,
                lon: -number(fields[5], "longitude")?,
                dxcc: !primary.starts_with('*'),
            };
            table.add_entity(entity, body.split(',').map(str::to_owned));
        }
        Ok(table)
    }

    pub fn len(&self) -> usize {
        self.entities.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }

    fn by_prefix(&self, text: &str) -> Option<Hit> {
        (1..=text.len())
            .rev()
            .filter(|&n| text.is_char_boundary(n))
            .find_map(|n| self.prefixes.get(&text[..n]))
            .copied()
    }

    fn by_call(&self, call: &str) -> Option<Hit> {
        self.exact
            .get(call)
            .copied()
            .or_else(|| self.by_prefix(call))
    }

    /// The entity a callsign belongs to.
    pub fn lookup(&self, call: &str) -> Option<&Entity> {
        self.hit(call).map(|h| &self.entities[h.index])
    }

    /// The CQ and ITU zones of a callsign: its entity's, unless its prefix or callsign entry
    /// says otherwise (Country Files put the zones of, say, `VE7` or `UA9` on the prefix).
    pub fn zones(&self, call: &str) -> Option<(u8, u8)> {
        let hit = self.hit(call)?;
        let entity = &self.entities[hit.index];
        Some((
            hit.cq.unwrap_or(entity.cq_zone),
            hit.itu.unwrap_or(entity.itu_zone),
        ))
    }

    fn hit(&self, call: &str) -> Option<Hit> {
        let call = call.trim().to_ascii_uppercase();
        if let Some(&h) = self.exact.get(&call) {
            return Some(h);
        }
        let mut parts: Vec<&str> = call
            .split('/')
            .filter(|p| !p.is_empty())
            .filter(|p| !SUFFIXES.contains(p))
            .filter(|p| !(p.len() == 1 && p.chars().all(|c| c.is_ascii_digit())))
            .collect();
        // For `VP8/G4ABC` the shorter part is the prefix of the place being visited.
        parts.sort_by_key(|p| p.len());
        parts.into_iter().find_map(|p| self.by_call(p))
    }
}

/// The number between `open` and `close` in a Country Files token, such as the CQ zone in
/// `AA0(4)[7]`.
fn override_in(token: &str, open: char, close: char) -> Option<u8> {
    let start = token.find(open)? + 1;
    let len = token[start..].find(close)?;
    token[start..start + len].trim().parse().ok()
}

/// Removes the per-prefix overrides `(cq)`, `[itu]`, `<lat/lon>`, `{continent}` and `~tz~`.
fn strip_overrides(token: &str) -> &str {
    token
        .find(['(', '[', '<', '{', '~'])
        .map_or(token, |i| &token[..i])
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTY: &str = "\
United States:            05:  08:  NA:   37.53:    91.67:     5.0:  K:\r
    AA,AB,K,N,W,=W1AW/KH6(31)[61];\r
England:                  14:  27:  EU:   52.77:     1.47:     0.0:  G:\r
    2E,G,M,=G4ABC;\r
New Zealand:              32:  60:  OC:  -41.28:  -174.78:   -12.0:  ZL:\r
    ZL,ZM<-41.3/-174.8>{OC}~-12.0~;\r
Falkland Islands:         13:  16:  SA:  -51.70:    59.16:     4.0:  VP8:\r
    VP8,=VP8LP;\r
Sicily:                   15:  28:  EU:   37.50:   -14.00:    -1.0:  *IT9:\r
    =IT9X;\r
";

    fn table() -> DxccTable {
        DxccTable::parse(CTY).unwrap()
    }

    #[test]
    fn parses_entities() {
        let t = table();
        assert_eq!(t.len(), 5);
        let nz = t.lookup("ZL1OSC").unwrap();
        assert_eq!(nz.name, "New Zealand");
        assert_eq!(nz.prefix, "ZL");
        assert_eq!((nz.cq_zone, nz.itu_zone), (32, 60));
        assert_eq!(nz.continent, "OC");
        // Country Files give west-positive longitudes.
        assert!((nz.lon - 174.78).abs() < 1e-9);
        assert!((t.lookup("K1ABC").unwrap().lon + 91.67).abs() < 1e-9);
    }

    #[test]
    fn longest_prefix_wins_and_exact_beats_prefix() {
        let t = table();
        assert_eq!(t.lookup("vp8abc").unwrap().prefix, "VP8");
        assert_eq!(t.lookup("G4ABC").unwrap().prefix, "G");
        assert_eq!(t.lookup("2E0XYZ").unwrap().prefix, "G");
        assert_eq!(t.lookup("W1AW").unwrap().prefix, "K");
        assert!(t.lookup("Q9ZZZ").is_none());
        assert!(t.lookup("").is_none());
    }

    #[test]
    fn portable_callsigns() {
        let t = table();
        assert_eq!(t.lookup("G4ABC/P").unwrap().prefix, "G");
        assert_eq!(t.lookup("G4ABC/MM").unwrap().prefix, "G");
        assert_eq!(t.lookup("K1ABC/3").unwrap().prefix, "K");
        assert_eq!(t.lookup("VP8/G4ABC").unwrap().prefix, "VP8");
        assert_eq!(t.lookup("G4ABC/VP8").unwrap().prefix, "VP8");
        assert_eq!(t.lookup("ZL1OSC/P").unwrap().prefix, "ZL");
    }

    #[test]
    fn wae_only_areas_are_flagged() {
        let t = table();
        let e = t.lookup("IT9X").unwrap();
        assert_eq!(e.prefix, "IT9");
        assert!(!e.dxcc);
        assert!(t.lookup("ZL1OSC").unwrap().dxcc);
    }

    #[test]
    fn wae_only_areas_count_for_their_dxcc_entity() {
        let dat = format!(
            "{CTY}Italy:                    15:  28:  EU:   42.82:   -12.58:    -1.0:  I:\r\n    I;\r\n"
        );
        let t = DxccTable::parse(&dat).unwrap();
        assert_eq!(t.dxcc_lookup("IT9X").unwrap().prefix, "I");
        assert_eq!(t.dxcc_lookup("I1ABC").unwrap().prefix, "I");
        assert_eq!(t.dxcc_lookup("ZL1OSC").unwrap().prefix, "ZL");
        // Without its parent in the file, a WAE area counts for nothing.
        assert!(table().dxcc_lookup("IT9X").is_none());
        // cty.csv: matched by entity number.
        let csv = "I,Italy,248,EU,15,28,42.82,-12.58,-1.0,I;\n\
                   *IT9,Sicily,248,EU,15,28,37.50,-14.00,-1.0,IT9;\n";
        let t = DxccTable::parse(csv).unwrap();
        assert_eq!(t.dxcc_lookup("IT9ABC").unwrap().name, "Italy");
    }

    #[test]
    fn zone_overrides_on_prefixes_and_calls() {
        let t = table();
        assert_eq!(t.zones("K1ABC"), Some((5, 8)));
        assert_eq!(t.zones("W1AW/KH6"), Some((31, 61)));
        assert_eq!(t.zones("ZL1OSC"), Some((32, 60)));
        assert_eq!(t.zones("Q9ZZZ"), None);
        let csv = "K,United States,291,NA,5,8,37.60,91.87,5.0,AA K N W AA0(4)[7] =N2NL/MM(7);\r\n";
        let t = DxccTable::parse(csv).unwrap();
        assert_eq!(t.zones("AA0ABC"), Some((4, 7)));
        assert_eq!(t.zones("N2NL/MM"), Some((7, 8)));
    }

    #[test]
    fn rejects_text_that_is_not_cty() {
        assert!(DxccTable::parse("").is_err());
        assert!(DxccTable::parse("hello world").is_err());
        assert!(DxccTable::parse("A:B:C;").is_err());
    }

    #[test]
    fn reads_the_csv_layout_with_adif_numbers() {
        let csv = "\
K,United States,291,NA,5,8,37.60,91.87,5.0,AA K N W =N2NL/MM(7) AA0(4)[7];\r
ZL,New Zealand,170,OC,32,60,-41.28,-174.78,-12.0,ZL ZM =ZL1OSC/B;\r
";
        let t = DxccTable::parse(csv).unwrap();
        assert_eq!(t.len(), 2);
        let k = t.lookup("AA0ABC").unwrap();
        assert_eq!((k.prefix.as_str(), k.adif), ("K", Some(291)));
        assert_eq!(t.lookup("ZL1OSC/B").unwrap().adif, Some(170));
        assert!((t.lookup("ZM4A").unwrap().lon - 174.78).abs() < 1e-9);
        assert_eq!(table().lookup("G4ABC").unwrap().adif, None);
    }

    /// Run with `CTY_FILE=path cargo test -p shackcore real_file -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs a real cty file"]
    fn real_file() {
        let text = std::fs::read_to_string(std::env::var("CTY_FILE").unwrap()).unwrap();
        let t = DxccTable::parse(&text).unwrap();
        println!("{} entities", t.len());
        for (call, want) in [
            ("ZL1OSC", "ZL"),
            ("K1ABC", "K"),
            ("G4ABC", "G"),
            ("OR4TN", "CE9"),
            ("MR6TMS", "GM"),
            ("VP8/G4ABC", "VP8"),
            ("3Y0J", "3Y/b"),
            ("VK9DS", "VK9X"),
            ("W1AW/KH6", "KH6"),
            ("JA1XX", "JA"),
            ("DL1ABC/P", "DL"),
        ] {
            let e = t.lookup(call).unwrap_or_else(|| panic!("{call} not found"));
            println!("{call} -> {} ({}) adif {:?}", e.name, e.prefix, e.adif);
            assert_eq!(e.prefix, want, "{call}");
        }
    }
}
