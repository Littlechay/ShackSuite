//! Radio noise at a receiving site, after ITU-R Recommendation P.372: atmospheric noise from
//! lightning, man-made noise for a rural site, and galactic noise, combined as P.372 §8 says.
//!
//! Atmospheric noise is what makes the low bands hard at night, above all in the tropics and
//! in summer: thunderstorms anywhere within a few thousand kilometres are heard by the same
//! night-time sky wave that carries the signal. Its level comes from the CCIR Report 322
//! maps (see `data/README.md`): for each season and each four-hour block of local time, a
//! Fourier series in latitude and longitude gives the median noise at 1 MHz, and a pair of
//! polynomials carries it to other frequencies (Lucas and Harper, NBS Technical Note 318).
//! The evaluation follows the ITU-R reference implementation (`P372/Src/P372/Noise.c` in
//! the ITU-R-HF repository): its `GetFamParameters`, `AtmosphericNoise` and `Noise`.
//!
//! Noise here is Fa: dB above the thermal noise kT₀b, b = 1 Hz. Fa − 204 is dBW in 1 Hz.

use std::f64::consts::PI;
use std::sync::OnceLock;

/// The four seasons the maps were made for, named by the months of the northern year. The
/// southern hemisphere's own season is chosen inside each set.
static FILES: [&str; 4] = [
    include_str!("../../data/p372/noise_djf.txt"),
    include_str!("../../data/p372/noise_mam.txt"),
    include_str!("../../data/p372/noise_jja.txt"),
    include_str!("../../data/p372/noise_son.txt"),
];

/// Terms of the Fourier series: sines of latitude, and sines of longitude for each.
const LAT_TERMS: usize = 29;
const LON_TERMS: usize = 15;
/// Four-hour blocks of local time in a day.
const BLOCKS: usize = 6;
/// Rows of the frequency and decile polynomials: six time blocks, north then south.
const ROWS: usize = 12;

/// Thermal noise in 1 Hz at 288 K (dBW): Fa is measured from here.
pub const KT0_DBW: f64 = -204.0;

/// One season's coefficients, in the layout of the reference implementation.
struct Season {
    /// `[block][16][29]`: 15 longitude harmonics and a constant, for each latitude term.
    fakp: Vec<f64>,
    /// `[block][2]`: an offset and a slope in latitude.
    fakabp: Vec<f64>,
    /// `[5][row][5]`: polynomials in log₁₀ f for the upper and lower deciles and their spreads.
    dud: Vec<f64>,
    /// `[row][14]`: the two polynomials that carry the 1 MHz level to other frequencies.
    fam: Vec<f64>,
}

fn seasons() -> &'static [Season; 4] {
    static SEASONS: OnceLock<[Season; 4]> = OnceLock::new();
    SEASONS.get_or_init(|| std::array::from_fn(|i| read_season(FILES[i])))
}

/// Reads one season: sections headed by a line such as `fakp(29,16,6)`, then the numbers,
/// five to a line, in Fortran order (which is the order the reference reshapes them in).
fn read_season(text: &str) -> Season {
    let mut sections: Vec<(&str, Vec<f64>)> = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if line.starts_with(|c: char| c.is_ascii_alphabetic()) {
            let name = line.split('(').next().unwrap_or(line);
            sections.push((name, Vec::new()));
        } else {
            let (_, values) = sections
                .last_mut()
                .expect("a noise coefficient file starts with a heading");
            values.extend(line.split_whitespace().map(|v| {
                v.parse::<f64>()
                    .expect("a noise coefficient file holds numbers")
            }));
        }
    }
    let mut take = |name: &str, len: usize| -> Vec<f64> {
        let at = sections
            .iter()
            .position(|(n, _)| *n == name)
            .unwrap_or_else(|| panic!("a noise coefficient file lacks {name}"));
        let values = std::mem::take(&mut sections[at].1);
        assert_eq!(values.len(), len, "{name} has the wrong number of values");
        values
    };
    Season {
        fakp: take("fakp", BLOCKS * 16 * LAT_TERMS),
        fakabp: take("fakabp", BLOCKS * 2),
        dud: take("dud", 5 * ROWS * 5),
        fam: take("fam", ROWS * 14),
    }
}

/// The set of maps for a month (1 to 12).
fn season(month: u32) -> &'static Season {
    let i = match month {
        12 | 1 | 2 => 0,
        3..=5 => 1,
        6..=8 => 2,
        _ => 3,
    };
    &seasons()[i]
}

/// A source of noise: its median and how far above and below it the noise is on one hour
/// in ten (dB).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Component {
    pub fa: f64,
    pub upper: f64,
    pub lower: f64,
}

/// Man-made noise at a rural site (P.372 table 1, category C).
pub fn rural(mhz: f64) -> Component {
    Component {
        fa: 67.2 - 27.7 * mhz.log10(),
        upper: 9.2,
        lower: 4.6,
    }
}

/// Galactic noise. It reaches the ground only above the F2 layer's critical frequency; like
/// the reference, this doesn't check that, which matters little on the bands it's above
/// atmospheric and man-made noise.
pub fn galactic(mhz: f64) -> Component {
    Component {
        fa: 52.0 - 23.0 * mhz.log10(),
        upper: 2.0,
        lower: 2.0,
    }
}

/// One time block's atmospheric noise at a place: the 1 MHz median, and the row of the
/// frequency polynomials (the block, or the block + 6 south of the equator).
#[derive(Debug, Clone, Copy)]
struct Block {
    fam_1mhz: f64,
    row: usize,
}

impl Block {
    /// `GetFamParameters`, the part that doesn't depend on frequency.
    fn new(season: &Season, block: usize, lat: f64, lon: f64) -> Self {
        // Half the east longitude (0 to π), and the colatitude from the south pole (0 to π).
        let q_lon = lon.to_radians().rem_euclid(2.0 * PI) / 2.0;
        let q_lat = lat.to_radians() + PI / 2.0;
        let lon_sin: [f64; LON_TERMS] = std::array::from_fn(|k| ((k + 1) as f64 * q_lon).sin());
        let fakp = &season.fakp[block * 16 * LAT_TERMS..(block + 1) * 16 * LAT_TERMS];
        let mut sum = 0.0;
        for j in 0..LAT_TERMS {
            let mut z = fakp[LON_TERMS * LAT_TERMS + j];
            for (k, s) in lon_sin.iter().enumerate() {
                z += s * fakp[k * LAT_TERMS + j];
            }
            sum += ((j + 1) as f64 * q_lat).sin() * z;
        }
        Self {
            fam_1mhz: sum + season.fakabp[2 * block] + season.fakabp[2 * block + 1] * q_lat,
            row: if lat < 0.0 { block + BLOCKS } else { block },
        }
    }

    /// `GetFamParameters`, the rest: the median at `mhz` and its upper and lower deciles.
    fn at(&self, season: &Season, mhz: f64) -> Component {
        let fam = &season.fam[self.row * 14..(self.row + 1) * 14];
        let poly = |u: f64| {
            let mut pz = u * fam[0] + fam[1];
            let mut px = u * fam[7] + fam[8];
            for j in 2..7 {
                pz = u * pz + fam[j];
                px = u * px + fam[j + 7];
            }
            (pz, px)
        };
        let (pz, px) = poly(-0.75);
        let cz = self.fam_1mhz * (2.0 - pz) - px;
        let (pz, px) = poly((8.0 * 2f64.powf(mhz.log10()) - 11.0) / 4.0);
        let mut x = mhz.min(20.0).log10();
        let mut decile = |j: usize| {
            if j == 4 && mhz > 10.0 {
                x = 1.0;
            }
            let c = &season.dud[j * ROWS * 5 + self.row * 5..][..5];
            c[1..].iter().fold(c[0], |y, &k| y * x + k)
        };
        Component {
            fa: cz * pz + px,
            upper: decile(0),
            lower: decile(1),
        }
    }
}

/// The noise at a receiving site at a moment, ready to be had on any frequency.
#[derive(Debug, Clone, Copy)]
pub struct Site {
    season: &'static Season,
    now: Block,
    next: Block,
    /// How far through the local time block (0 to 1).
    through: f64,
}

impl std::fmt::Debug for Season {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Season")
    }
}

impl Site {
    /// The site at `lat`, `lon` (degrees) at `unix` time.
    pub fn new(unix: i64, lat: f64, lon: f64) -> Self {
        let (_, month, _, hour) = super::model::civil(unix);
        let season = season(month);
        // Local mean time. The reference takes whole hours and whole 15° of longitude; here
        // both are exact, so the noise changes smoothly through the day.
        let local = (hour + lon / 15.0).rem_euclid(24.0);
        let block = ((local / 4.0) as usize).min(BLOCKS - 1);
        Self {
            season,
            now: Block::new(season, block, lat, lon),
            next: Block::new(season, (block + 1) % BLOCKS, lat, lon),
            through: (local % 4.0) / 4.0,
        }
    }

    /// Atmospheric noise on `mhz`: the two time blocks, blended in power (`AtmosphericNoise`).
    pub fn atmospheric(&self, mhz: f64) -> Component {
        let a = self.now.at(self.season, mhz);
        let b = self.next.at(self.season, mhz);
        let blend = |x: f64, y: f64| {
            let (x, y) = (power(x), power(y));
            10.0 * (x + (y - x) * self.through).log10()
        };
        Component {
            fa: blend(a.fa, b.fa),
            upper: blend(a.upper, b.upper),
            lower: blend(a.lower, b.lower),
        }
    }

    /// The median of all the noise on `mhz` (Fa, dB above kT₀b).
    pub fn fa(&self, mhz: f64) -> f64 {
        combine(&[self.atmospheric(mhz), galactic(mhz), rural(mhz)])
    }

    /// The same as dBW in 1 Hz.
    pub fn dbw_per_hz(&self, mhz: f64) -> f64 {
        self.fa(mhz) + KT0_DBW
    }
}

fn power(db: f64) -> f64 {
    10f64.powf(db / 10.0)
}

/// Combines noise sources as P.372 §8 does: each is taken as log-normal, with its spread set
/// by its upper decile for the upper estimate and its lower decile for the lower, and the
/// smaller of the two medians is kept, as the reference does.
pub fn combine(sources: &[Component]) -> f64 {
    let c = 10.0 / 10f64.ln();
    let median = |decile: fn(&Component) -> f64| {
        let mut alpha = 0.0;
        let mut beta = 0.0;
        let mut gamma = 0.0;
        let mut wide = false;
        for s in sources {
            let sigma = decile(s) / 1.282;
            let e = (s.fa / c + sigma * sigma / (2.0 * c * c)).exp();
            alpha += e;
            beta += e * e * ((sigma / c).powi(2).exp() - 1.0);
            gamma += (s.fa / c).exp();
            wide |= decile(s) > 12.0;
        }
        let sigma = if wide {
            c * (2.0 * (alpha / gamma).ln()).sqrt()
        } else {
            c * (1.0 + beta / (alpha * alpha)).ln().sqrt()
        };
        c * (alpha.ln() - sigma * sigma / (2.0 * c * c))
    };
    median(|s| s.upper).min(median(|s| s.lower))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-01-15 00:00 UTC, and 2026-07-15 00:00 UTC.
    const JANUARY: i64 = 1_768_435_200;
    const JULY: i64 = 1_784_073_600;

    /// The unix time when it is `hour` local mean time at `lon` on the day of `base`.
    fn at_local(base: i64, hour: f64, lon: f64) -> i64 {
        base + (((hour - lon / 15.0).rem_euclid(24.0)) * 3600.0) as i64
    }

    #[test]
    fn every_season_reads() {
        for s in seasons() {
            assert_eq!(s.fam.len(), ROWS * 14);
        }
    }

    #[test]
    fn a_summer_night_in_the_tropics_is_loud_on_the_low_bands() {
        // Northern Brazil, 22:00 local in January (southern summer): P.372 fig. 19's maps
        // put Fam at 1 MHz near 80–90 dB here, far above rural man-made noise (67 dB).
        let lon = -50.0;
        let site = Site::new(at_local(JANUARY, 22.0, lon), -5.0, lon);
        let a1 = site.atmospheric(1.0).fa;
        assert!((70.0..100.0).contains(&a1), "{a1}");
        assert!(site.atmospheric(3.6).fa > rural(3.6).fa + 5.0);
        // It falls steeply with frequency, and by 28 MHz it is below the galactic noise.
        assert!(site.atmospheric(14.1).fa < site.atmospheric(3.6).fa - 10.0);
        assert!(site.atmospheric(28.3).fa < galactic(28.3).fa);
    }

    #[test]
    fn by_day_and_at_high_latitudes_it_is_quieter() {
        let lon = -50.0;
        let night = Site::new(at_local(JANUARY, 22.0, lon), -5.0, lon).atmospheric(3.6);
        let noon = Site::new(at_local(JANUARY, 12.0, lon), -5.0, lon).atmospheric(3.6);
        assert!(noon.fa < night.fa - 15.0, "{noon:?} {night:?}");
        let lon = 20.0;
        let arctic = Site::new(at_local(JULY, 22.0, lon), 70.0, lon).atmospheric(3.6);
        let congo = Site::new(at_local(JULY, 22.0, lon), 0.0, lon).atmospheric(3.6);
        assert!(arctic.fa < congo.fa - 15.0, "{arctic:?} {congo:?}");
    }

    #[test]
    fn summer_is_noisier_than_winter() {
        // Nelson, NZ, at 23:00 local on 80 m.
        let (lat, lon) = (-41.27, 173.28);
        let summer = Site::new(at_local(JANUARY, 23.0, lon), lat, lon).atmospheric(3.6);
        let winter = Site::new(at_local(JULY, 23.0, lon), lat, lon).atmospheric(3.6);
        assert!(summer.fa > winter.fa, "{summer:?} {winter:?}");
    }

    #[test]
    fn the_combination_follows_the_loudest_source() {
        // Two equal sources with no spread add to 3 dB more; one far louder dominates.
        let quiet = |fa| Component {
            fa,
            upper: 0.01,
            lower: 0.01,
        };
        assert!((combine(&[quiet(50.0), quiet(50.0)]) - 53.01).abs() < 0.05);
        assert!((combine(&[quiet(80.0), quiet(40.0)]) - 80.0).abs() < 0.01);
        // Rural and galactic alone, about −150 dBW/Hz at 3 MHz (VOACAP's "rural").
        let fa = combine(&[rural(3.0), galactic(3.0)]);
        assert!((fa + KT0_DBW + 150.0).abs() < 2.0, "{fa}");
    }

    #[test]
    fn it_changes_smoothly_through_the_day() {
        let (lat, lon) = (-41.27, 173.28);
        let mut last: Option<f64> = None;
        for minutes in (0..24 * 60).step_by(10) {
            let fa = Site::new(JANUARY + minutes * 60, lat, lon).fa(7.1);
            if let Some(last) = last {
                assert!((fa - last).abs() < 3.0, "{minutes}: {last} → {fa}");
            }
            last = Some(fa);
        }
    }
}
