//! The CCIR numerical maps of foF2 and M(3000)F2 (see `data/README.md`): the monthly median
//! state of the F2 layer anywhere in the world, for a month, a time of day and a smoothed
//! sunspot number. This is the same method the International Reference Ionosphere and ITU-R
//! P.1239 use; the evaluation follows IRI's `GAMMA1` routine.

use std::sync::OnceLock;

/// The two sunspot levels the maps were made for are R12 = 0 and R12 = 100; between and a
/// little beyond them foF2 grows roughly in proportion. Above about 160 it stops growing
/// (CCIR Report 340), so higher values are taken as 160.
pub const MAX_R12: f64 = 160.0;

const F2_TIME: usize = 13; // 2 × 6 harmonics + 1
const F2_SPACE: usize = 76;
const M3_TIME: usize = 9; // 2 × 4 harmonics + 1
const M3_SPACE: usize = 49;
const PER_FILE: usize = F2_TIME * F2_SPACE * 2 + M3_TIME * M3_SPACE * 2;

/// How many powers of sin(modip) go with each longitude harmonic.
const F2_POWERS: [usize; 9] = [11, 11, 8, 4, 1, 0, 0, 0, 0];
const M3_POWERS: [usize; 7] = [6, 7, 5, 2, 1, 0, 0];

static FILES: [&str; 12] = [
    include_str!("../../data/ccir/ccir11.asc"),
    include_str!("../../data/ccir/ccir12.asc"),
    include_str!("../../data/ccir/ccir13.asc"),
    include_str!("../../data/ccir/ccir14.asc"),
    include_str!("../../data/ccir/ccir15.asc"),
    include_str!("../../data/ccir/ccir16.asc"),
    include_str!("../../data/ccir/ccir17.asc"),
    include_str!("../../data/ccir/ccir18.asc"),
    include_str!("../../data/ccir/ccir19.asc"),
    include_str!("../../data/ccir/ccir20.asc"),
    include_str!("../../data/ccir/ccir21.asc"),
    include_str!("../../data/ccir/ccir22.asc"),
];

/// One month's maps: for each of the two sunspot levels, the foF2 and M(3000)F2 coefficients
/// laid out `[space][time]`.
struct Month {
    f2: [Vec<f64>; 2],
    m3: [Vec<f64>; 2],
}

fn months() -> &'static [Month; 12] {
    static MONTHS: OnceLock<[Month; 12]> = OnceLock::new();
    MONTHS.get_or_init(|| std::array::from_fn(|i| read_month(FILES[i])))
}

/// Reads one file. The numbers run together (`0.52E+01-0.56E-01`), so they are split on the
/// fixed 15-character fields of the Fortran format (`1X,4E15.8`), not on spaces.
fn read_month(text: &str) -> Month {
    let mut values = Vec::with_capacity(PER_FILE);
    for line in text.lines() {
        let line = line.trim_end();
        let mut at = 1;
        while at + 15 <= line.len() {
            if let Ok(v) = line[at..at + 15].trim().parse::<f64>() {
                values.push(v);
            }
            at += 15;
        }
    }
    assert_eq!(values.len(), PER_FILE, "a CCIR coefficient file is short");
    // Fortran order: the time index varies fastest, then space, then the sunspot level.
    let take = |offset: usize, time: usize, space: usize, level: usize| -> Vec<f64> {
        let start = offset + level * time * space;
        values[start..start + time * space].to_vec()
    };
    let m3_offset = F2_TIME * F2_SPACE * 2;
    Month {
        f2: [take(0, F2_TIME, F2_SPACE, 0), take(0, F2_TIME, F2_SPACE, 1)],
        m3: [
            take(m3_offset, M3_TIME, M3_SPACE, 0),
            take(m3_offset, M3_TIME, M3_SPACE, 1),
        ],
    }
}

/// The coefficients for one month and sunspot number, ready to evaluate at any place and
/// time. Build one per month and solar level and reuse it: evaluating is cheap, building
/// involves a few thousand multiplications.
#[derive(Clone)]
pub struct Maps {
    f2: Vec<f64>,
    m3: Vec<f64>,
}

impl Maps {
    /// The maps for a month (1 to 12) and day of the month, blended with the neighbouring
    /// month so the values change smoothly through the year rather than jumping on the 1st.
    /// Each month's maps are taken as true in the middle of the month.
    pub fn new(month: u32, day: u32, r12: f64) -> Self {
        let month = month.clamp(1, 12) as usize - 1;
        let day = f64::from(day.clamp(1, 31));
        // How far through the month, from −0.5 (the 1st) to +0.5 (the 31st).
        let t = (day - 0.5) / 30.5 - 0.5;
        let other = if t < 0.0 {
            (month + 11) % 12
        } else {
            (month + 1) % 12
        };
        let w_other = t.abs();
        let r = (r12.clamp(0.0, MAX_R12)) / 100.0;
        let mix = |pick: fn(&Month) -> &[Vec<f64>; 2]| -> Vec<f64> {
            let (a, b) = (pick(&months()[month]), pick(&months()[other]));
            (0..a[0].len())
                .map(|i| {
                    let this = a[0][i] * (1.0 - r) + a[1][i] * r;
                    let next = b[0][i] * (1.0 - r) + b[1][i] * r;
                    this * (1.0 - w_other) + next * w_other
                })
                .collect()
        };
        Self {
            f2: mix(|m| &m.f2),
            m3: mix(|m| &m.m3),
        }
    }

    /// foF2 (MHz) at a place: `modip` is the modified dip latitude, `lat` and `lon` in
    /// degrees (east positive), `ut` the hour of day UTC (0 to 24).
    pub fn fof2(&self, modip: f64, lat: f64, lon: f64, ut: f64) -> f64 {
        gamma(&self.f2, F2_TIME, &F2_POWERS, modip, lat, lon, ut)
    }

    /// M(3000)F2: the ratio of the MUF for a 3000 km hop to foF2.
    pub fn m3000(&self, modip: f64, lat: f64, lon: f64, ut: f64) -> f64 {
        gamma(&self.m3, M3_TIME, &M3_POWERS, modip, lat, lon, ut)
    }
}

/// IRI's `GAMMA1`: the time harmonics first give a coefficient for each geographic function,
/// then the geographic functions (powers of sin(modip), times cos(lat)^k and the k-th
/// longitude harmonic) are summed.
fn gamma(
    coeffs: &[f64],
    time_terms: usize,
    powers: &[usize],
    modip: f64,
    lat: f64,
    lon: f64,
    ut: f64,
) -> f64 {
    let harmonics = (time_terms - 1) / 2;
    let hour = (15.0 * ut - 180.0).to_radians();
    let (s1, c1) = hour.sin_cos();
    let mut sines = [0.0; 6];
    let mut cosines = [0.0; 6];
    sines[0] = s1;
    cosines[0] = c1;
    for i in 1..harmonics {
        cosines[i] = c1 * cosines[i - 1] - s1 * sines[i - 1];
        sines[i] = c1 * sines[i - 1] + s1 * cosines[i - 1];
    }
    let space_terms = coeffs.len() / time_terms;
    let coef = |i: usize| -> f64 {
        let xc = &coeffs[i * time_terms..(i + 1) * time_terms];
        let mut v = xc[0];
        for j in 0..harmonics {
            v += xc[2 * j + 1] * sines[j] + xc[2 * j + 2] * cosines[j];
        }
        v
    };
    debug_assert_eq!(
        space_terms,
        powers[0] + 1 + powers[1..].iter().map(|p| 2 * (p + 1)).sum::<usize>()
    );

    let s = modip.to_radians().sin();
    let mut sin_powers = [1.0; 13];
    let mut sum = coef(0);
    let mut ss = s;
    for (j, power) in sin_powers
        .iter_mut()
        .enumerate()
        .take(powers[0] + 1)
        .skip(1)
    {
        sum += coef(j) * ss;
        *power = ss;
        ss *= s;
    }
    sin_powers[powers[0] + 1] = ss;
    let mut np = powers[0];
    let c = lat.to_radians().cos();
    let mut cos_power = c;
    for (k, &p) in powers.iter().enumerate().skip(1) {
        let (s2, s1) = (lon * k as f64).to_radians().sin_cos();
        for &sp in &sin_powers[..=p] {
            np += 1;
            sum += coef(np) * sp * cos_power * s1;
            np += 1;
            sum += coef(np) * sp * cos_power * s2;
        }
        cos_power *= c;
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_month_reads() {
        for m in months() {
            assert_eq!(m.f2[0].len(), F2_TIME * F2_SPACE);
            assert_eq!(m.m3[1].len(), M3_TIME * M3_SPACE);
        }
    }

    #[test]
    fn the_first_coefficient_is_the_files_first_number() {
        // ccir11.asc begins 0.52396593E+01.
        assert!((months()[0].f2[0][0] - 5.2396593).abs() < 1e-9);
    }
}
