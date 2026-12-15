//! Antennas for the propagation model: the gain (dBi) of an antenna towards a ray that leaves
//! at a given elevation angle on a given heading, on a given frequency.
//!
//! Each typical antenna is a free-space pattern (its peak gain, and how that falls away in
//! azimuth and elevation) above a flat ground of a chosen kind. The ground's reflection is
//! worked out by image theory with the Fresnel coefficients of the ground's permittivity and
//! conductivity (ITU-R P.527), so a dipole's height and a vertical's ground set its low-angle
//! gain, as they do in NEC. Figures for the arrays (gain, beamwidth, front-to-back) are
//! typical of published designs, not any one product.
//!
//! The ground is taken as flat in every direction for now. [`Antenna::terrain_db`] is where
//! the shape of the land round the station will come in: it is given the heading and the
//! elevation angle, so a hill to the north or a slope down to the sea can change the gain on
//! those headings only.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Speed of light over 1 MHz: the wavelength (m) is this over the frequency (MHz).
const C_MHZ: f64 = 299.792_458;
/// Lowest elevation angle (degrees) used: below it every real ground swallows the ray.
const MIN_ELEVATION: f64 = 1.0;

/// What the ground round the antenna is like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Ground {
    /// The sea, or a beach right by it: by far the best for verticals.
    SeaWater,
    /// Wet ground: marsh, pasture, river flats.
    Wet,
    /// Average ground: most farmland and suburbs.
    #[default]
    Average,
    /// Dry or rocky ground, sand, city.
    Dry,
}

impl Ground {
    /// Relative permittivity and conductivity (S/m), after ITU-R P.527.
    fn constants(self) -> (f64, f64) {
        match self {
            Self::SeaWater => (70.0, 5.0),
            Self::Wet => (30.0, 0.01),
            Self::Average => (13.0, 0.005),
            Self::Dry => (5.0, 0.001),
        }
    }
}

/// How a vertical's ground system is laid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Radials {
    /// Four or fewer radials on the ground, or a ground rod.
    Few,
    /// Eight to sixteen.
    #[default]
    Some,
    /// Thirty-two or more, or an elevated ground plane.
    Many,
}

impl Radials {
    /// Loss in the ground system (dB).
    fn loss_db(self) -> f64 {
        match self {
            Self::Few => 3.0,
            Self::Some => 1.5,
            Self::Many => 0.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Polarisation {
    Horizontal,
    Vertical,
}

/// The kind of antenna, with what the model needs to know about it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AntennaModel {
    /// What the model assumed before antennas could be set: 2 dBi in every direction at
    /// every angle. A fair stand-in for an unknown station.
    Reference,
    /// A horizontal half-wave dipole (or a fan or trap dipole on each of its bands), with its
    /// broadside on `azimuth_deg`.
    Dipole { height_m: f64 },
    /// A dipole with its middle up on a mast and the ends sloping down.
    InvertedV { apex_m: f64 },
    /// An end-fed half-wave or random wire, run roughly horizontal.
    EndFed { height_m: f64 },
    /// A quarter-wave vertical: on the ground (`base_m` 0) with radials, or raised with an
    /// elevated ground plane.
    Vertical {
        #[serde(default)]
        base_m: f64,
        #[serde(default)]
        radials: Radials,
    },
    /// A Yagi of `elements` elements.
    Yagi { elements: u8, height_m: f64 },
    /// A hexagonal beam (two elements, broadband).
    HexBeam { height_m: f64 },
    /// A Moxon rectangle (two elements, high front-to-back).
    Moxon { height_m: f64 },
    /// A cubical quad of `elements` elements.
    Quad { elements: u8, height_m: f64 },
    /// A small transmitting (magnetic) loop, standing upright, `diameter_m` across.
    MagLoop { diameter_m: f64, height_m: f64 },
    /// Anything else, described by its figures.
    Custom {
        polarisation: Polarisation,
        /// Peak gain in free space (dBi).
        gain_dbi: f64,
        /// Half-power beamwidth in azimuth (degrees); 360 for all round.
        beamwidth_deg: f64,
        /// Front-to-back ratio (dB); 0 for all round.
        front_to_back_db: f64,
        /// Height of the middle of the antenna above the ground (m).
        height_m: f64,
        /// Losses: matching, feeder, traps (dB).
        #[serde(default)]
        loss_db: f64,
    },
}

/// An antenna, as the propagation model uses it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Antenna {
    pub model: AntennaModel,
    /// Where it points (degrees from true north): a beam's boresight, a dipole's broadside.
    #[serde(default)]
    pub azimuth_deg: f64,
    /// On a rotator: taken to be turned towards each path.
    #[serde(default)]
    pub rotatable: bool,
    #[serde(default)]
    pub ground: Ground,
}

impl Default for Antenna {
    fn default() -> Self {
        Self {
            model: AntennaModel::Reference,
            azimuth_deg: 0.0,
            rotatable: false,
            ground: Ground::Average,
        }
    }
}

/// A complex number, for the ground's reflection.
#[derive(Debug, Clone, Copy)]
struct Cx(f64, f64);

impl Cx {
    fn add(self, o: Cx) -> Cx {
        Cx(self.0 + o.0, self.1 + o.1)
    }
    fn sub(self, o: Cx) -> Cx {
        Cx(self.0 - o.0, self.1 - o.1)
    }
    fn mul(self, o: Cx) -> Cx {
        Cx(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
    }
    fn div(self, o: Cx) -> Cx {
        let d = o.0 * o.0 + o.1 * o.1;
        Cx(
            (self.0 * o.0 + self.1 * o.1) / d,
            (self.1 * o.0 - self.0 * o.1) / d,
        )
    }
    fn scale(self, k: f64) -> Cx {
        Cx(self.0 * k, self.1 * k)
    }
    fn abs(self) -> f64 {
        self.0.hypot(self.1)
    }
    fn sqrt(self) -> Cx {
        let r = self.abs();
        let re = ((r + self.0) / 2.0).max(0.0).sqrt();
        let im = ((r - self.0) / 2.0).max(0.0).sqrt();
        Cx(re, if self.1 < 0.0 { -im } else { im })
    }
    fn expi(phase: f64) -> Cx {
        Cx(phase.cos(), phase.sin())
    }
}

/// The ground's reflection coefficient for a ray meeting it at `elevation` degrees.
fn reflection(ground: Ground, polarisation: Polarisation, elevation: f64, mhz: f64) -> Cx {
    let (er, sigma) = ground.constants();
    let lambda = C_MHZ / mhz;
    let eps = Cx(er, -60.0 * sigma * lambda);
    let (s, c) = elevation.to_radians().sin_cos();
    let root = eps.sub(Cx(c * c, 0.0)).sqrt();
    match polarisation {
        Polarisation::Horizontal => Cx(s, 0.0).sub(root).div(Cx(s, 0.0).add(root)),
        Polarisation::Vertical => {
            let es = eps.scale(s);
            es.sub(root).div(es.add(root))
        }
    }
}

/// |direct + reflected| for a source `height` metres up: from 0 (cancelled) to 2 (+6 dB).
fn ground_factor(
    ground: Ground,
    polarisation: Polarisation,
    height: f64,
    elevation: f64,
    mhz: f64,
) -> f64 {
    let lambda = C_MHZ / mhz;
    let delay = 4.0 * std::f64::consts::PI * height / lambda * elevation.to_radians().sin();
    let r = reflection(ground, polarisation, elevation, mhz);
    Cx(1.0, 0.0).add(r.mul(Cx::expi(-delay))).abs()
}

fn db(field: f64) -> f64 {
    20.0 * field.max(1e-4).log10()
}

/// A beam's free-space figures: peak gain (dBi), azimuth beamwidth (degrees), front-to-back
/// ratio (dB).
fn beam_figures(model: &AntennaModel) -> Option<(f64, f64, f64)> {
    Some(match *model {
        AntennaModel::Yagi { elements, .. } => match elements {
            0..=2 => (6.2, 66.0, 12.0),
            3 => (8.0, 60.0, 20.0),
            4 => (9.2, 54.0, 22.0),
            5 => (10.2, 48.0, 22.0),
            6 => (11.0, 44.0, 23.0),
            7 => (11.6, 40.0, 23.0),
            _ => (12.2, 38.0, 24.0),
        },
        AntennaModel::HexBeam { .. } => (5.8, 70.0, 16.0),
        AntennaModel::Moxon { .. } => (6.0, 72.0, 25.0),
        AntennaModel::Quad { elements, .. } => match elements {
            0..=2 => (7.2, 62.0, 18.0),
            3 => (9.0, 56.0, 22.0),
            _ => (10.0, 50.0, 22.0),
        },
        AntennaModel::Custom {
            gain_dbi,
            beamwidth_deg,
            front_to_back_db,
            ..
        } if beamwidth_deg < 360.0 => (gain_dbi, beamwidth_deg, front_to_back_db),
        _ => return None,
    })
}

/// A beam's pattern relative to its peak (dB), `off` degrees off boresight in azimuth.
fn beam_pattern(off: f64, elevation: f64, beamwidth: f64, front_to_back: f64) -> f64 {
    let off = (off + 540.0).rem_euclid(360.0) - 180.0;
    let main = -12.0 * (off / beamwidth).powi(2) - 12.0 * (elevation / (1.3 * beamwidth)).powi(2);
    main.max(-front_to_back)
}

/// A half-wave dipole's field relative to its peak, `off` degrees off broadside in azimuth.
fn dipole_field(off: f64, elevation: f64) -> f64 {
    let cos_psi = elevation.to_radians().cos() * off.to_radians().sin();
    let sin_psi = (1.0 - cos_psi * cos_psi).max(1e-9).sqrt();
    ((std::f64::consts::FRAC_PI_2 * cos_psi).cos() / sin_psi).abs()
}

/// A half-wave vertical's field relative to its peak (at the horizon).
fn vertical_field(elevation: f64) -> f64 {
    let e = elevation.to_radians();
    (std::f64::consts::FRAC_PI_2 * e.sin()).cos() / e.cos().max(1e-6)
}

/// A small loop's efficiency (dB): a single turn of 22 mm copper, and 0.01 Ω in the capacitor
/// and joints.
fn mag_loop_efficiency_db(diameter: f64, mhz: f64) -> f64 {
    let c = std::f64::consts::PI * diameter;
    let lambda = C_MHZ / mhz;
    let radiation = 197.0 * (c / lambda).powi(4);
    let skin = (std::f64::consts::PI * mhz * 1e6 * 4e-7 * std::f64::consts::PI / 5.8e7).sqrt();
    let loss = c / (std::f64::consts::PI * 0.022) * skin + 0.01;
    10.0 * (radiation / (radiation + loss)).log10()
}

impl Antenna {
    /// The gain (dBi) towards a ray leaving at `elevation` degrees on `heading` (degrees from
    /// true north), on `mhz`. An antenna on a rotator is taken to be turned towards the
    /// heading. With `heading` unknown (`None`), as for the far station's antenna, the gain is
    /// the average all the way round.
    pub fn gain_dbi(&self, heading: Option<f64>, elevation: f64, mhz: f64) -> f64 {
        if self.model == AntennaModel::Reference {
            return 2.0;
        }
        let elevation = elevation.clamp(MIN_ELEVATION, 90.0);
        match heading {
            Some(h) => {
                let off = if self.rotatable {
                    0.0
                } else {
                    h - self.azimuth_deg
                };
                self.gain_off(off, elevation, mhz) + self.terrain_db(h, elevation)
            }
            None => {
                let n = 24;
                let mean = (0..n)
                    .map(|i| 10f64.powf(self.gain_off(i as f64 * 15.0, elevation, mhz) / 10.0))
                    .sum::<f64>()
                    / f64::from(n);
                10.0 * mean.log10()
            }
        }
    }

    /// What the land round the station does on a heading: nothing yet (flat ground). Terrain
    /// modelling will add the horizon and the slope of the ground on each heading here.
    fn terrain_db(&self, _heading: f64, _elevation: f64) -> f64 {
        0.0
    }

    /// The gain `off` degrees off where the antenna points.
    fn gain_off(&self, off: f64, el: f64, mhz: f64) -> f64 {
        let g = self.ground;
        let lambda = C_MHZ / mhz;
        let h = Polarisation::Horizontal;
        let v = Polarisation::Vertical;
        match self.model {
            AntennaModel::Reference => 2.0,
            AntennaModel::Dipole { height_m } => {
                2.15 + db(dipole_field(off, el)) + db(ground_factor(g, h, height_m, el, mhz))
            }
            AntennaModel::InvertedV { apex_m } => {
                // Lower in effect than the apex, and the drooping legs fill in the ends.
                let field = (0.7 * dipole_field(off, el).powi(2) + 0.3).sqrt();
                1.65 + db(field) + db(ground_factor(g, h, 0.8 * apex_m, el, mhz))
            }
            AntennaModel::EndFed { height_m } => {
                1.15 + db(dipole_field(off, el)) + db(ground_factor(g, h, height_m, el, mhz))
            }
            AntennaModel::Vertical { base_m, radials } => {
                // The monopole and its image are a half-wave vertical whose middle is at the
                // base; the ground takes the place of the image. Half the power of a free
                // dipole goes into the ground's half space, hence the 3 dB.
                let centre = base_m + lambda / 8.0;
                let reflect = if base_m <= 0.0 { 0.0 } else { centre };
                2.15 + db(vertical_field(el)) + db(ground_factor(g, v, reflect, el, mhz))
                    - 3.0
                    - radials.loss_db()
            }
            AntennaModel::MagLoop {
                diameter_m,
                height_m,
            } => {
                // Upright: vertically polarised at low angles, a figure of eight in the
                // plane of the loop that fills in overhead.
                let off_r = off.to_radians();
                let field = (off_r.cos().powi(2) + (el.to_radians().sin() * off_r.sin()).powi(2))
                    .sqrt()
                    .max(0.1);
                1.76 + db(field)
                    + db(ground_factor(g, v, height_m + diameter_m / 2.0, el, mhz))
                    + mag_loop_efficiency_db(diameter_m, mhz)
            }
            AntennaModel::Custom {
                polarisation,
                gain_dbi,
                height_m,
                loss_db,
                beamwidth_deg,
                ..
            } if beamwidth_deg >= 360.0 => {
                gain_dbi + db(ground_factor(g, polarisation, height_m, el, mhz)) - loss_db
            }
            ref model => {
                let (peak, bw, fb) = beam_figures(model).expect("the rest are beams");
                let (height, pol, loss) = match *model {
                    AntennaModel::Yagi { height_m, .. }
                    | AntennaModel::HexBeam { height_m }
                    | AntennaModel::Moxon { height_m }
                    | AntennaModel::Quad { height_m, .. } => (height_m, h, 0.0),
                    AntennaModel::Custom {
                        height_m,
                        polarisation,
                        loss_db,
                        ..
                    } => (height_m, polarisation, loss_db),
                    _ => unreachable!("only beams have beam figures"),
                };
                peak + beam_pattern(off, el, bw, fb) + db(ground_factor(g, pol, height, el, mhz))
                    - loss
            }
        }
    }

    /// Checks the figures are sensible, returning what is wrong.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut range = |name: &str, v: f64, lo: f64, hi: f64| {
            if !(lo..=hi).contains(&v) {
                out.push(format!("{name} must be between {lo} and {hi}"));
            }
        };
        match self.model {
            AntennaModel::Reference => {}
            AntennaModel::Dipole { height_m }
            | AntennaModel::EndFed { height_m }
            | AntennaModel::HexBeam { height_m }
            | AntennaModel::Moxon { height_m } => range("height", height_m, 0.5, 300.0),
            AntennaModel::InvertedV { apex_m } => range("apex height", apex_m, 1.0, 300.0),
            AntennaModel::Vertical { base_m, .. } => range("base height", base_m, 0.0, 100.0),
            AntennaModel::Yagi { elements, height_m }
            | AntennaModel::Quad { elements, height_m } => {
                range("elements", f64::from(elements), 2.0, 12.0);
                range("height", height_m, 0.5, 300.0);
            }
            AntennaModel::MagLoop {
                diameter_m,
                height_m,
            } => {
                range("diameter", diameter_m, 0.2, 5.0);
                range("height", height_m, 0.0, 100.0);
            }
            AntennaModel::Custom {
                gain_dbi,
                beamwidth_deg,
                front_to_back_db,
                height_m,
                loss_db,
                ..
            } => {
                range("gain", gain_dbi, -20.0, 25.0);
                range("beamwidth", beamwidth_deg, 10.0, 360.0);
                range("front-to-back", front_to_back_db, 0.0, 40.0);
                range("height", height_m, 0.0, 300.0);
                range("loss", loss_db, 0.0, 30.0);
            }
        }
        range("azimuth", self.azimuth_deg, 0.0, 360.0);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ant(model: AntennaModel, ground: Ground) -> Antenna {
        Antenna {
            model,
            azimuth_deg: 0.0,
            rotatable: false,
            ground,
        }
    }

    /// The elevation (degrees) and gain (dBi) of the peak, broadside.
    fn peak(a: &Antenna, mhz: f64) -> (f64, f64) {
        (1..=90)
            .map(|e| (f64::from(e), a.gain_dbi(Some(0.0), f64::from(e), mhz)))
            .max_by(|x, y| x.1.total_cmp(&y.1))
            .unwrap()
    }

    #[test]
    fn a_half_wave_high_dipole_peaks_near_30_degrees_at_about_7_dbi() {
        // λ/2 up on 20 m: NEC gives about 7.5 dBi at 27° over average ground.
        let a = ant(AntennaModel::Dipole { height_m: 10.6 }, Ground::Average);
        let (el, g) = peak(&a, 14.1);
        assert!((24.0..=32.0).contains(&el), "{el}");
        assert!((6.5..=8.5).contains(&g), "{g}");
        // Raising it lowers the angle.
        let high = ant(AntennaModel::Dipole { height_m: 21.2 }, Ground::Average);
        assert!(peak(&high, 14.1).0 < el - 8.0);
        // Off the ends it is far weaker at low angles.
        assert!(a.gain_dbi(Some(90.0), 10.0, 14.1) < a.gain_dbi(Some(0.0), 10.0, 14.1) - 10.0);
    }

    #[test]
    fn a_low_dipole_is_nvis() {
        let a = ant(AntennaModel::Dipole { height_m: 8.0 }, Ground::Average);
        let (el, _) = peak(&a, 3.6);
        assert!(el > 70.0, "{el}");
        assert!(a.gain_dbi(Some(0.0), 5.0, 3.6) < -5.0);
    }

    #[test]
    fn a_vertical_by_the_sea_beats_one_on_dry_ground_low_down() {
        let model = AntennaModel::Vertical {
            base_m: 0.0,
            radials: Radials::Many,
        };
        let sea = ant(model.clone(), Ground::SeaWater);
        let dry = ant(model, Ground::Dry);
        let at5 = |a: &Antenna| a.gain_dbi(Some(0.0), 5.0, 7.1);
        assert!(at5(&sea) > at5(&dry) + 5.0, "{} {}", at5(&sea), at5(&dry));
        // All round, and about 0 dBi at its best over average ground.
        let avg = ant(
            AntennaModel::Vertical {
                base_m: 0.0,
                radials: Radials::Some,
            },
            Ground::Average,
        );
        assert!(
            (avg.gain_dbi(Some(0.0), 20.0, 7.1) - avg.gain_dbi(Some(123.0), 20.0, 7.1)).abs()
                < 1e-9
        );
        let (_, g) = peak(&avg, 7.1);
        assert!((-2.5..=2.5).contains(&g), "{g}");
    }

    #[test]
    fn a_beam_has_gain_forward_and_little_behind() {
        let mut yagi = ant(
            AntennaModel::Yagi {
                elements: 3,
                height_m: 15.0,
            },
            Ground::Average,
        );
        let (_, g) = peak(&yagi, 14.1);
        assert!((11.5..=14.5).contains(&g), "{g}");
        let front = yagi.gain_dbi(Some(0.0), 10.0, 14.1);
        let back = yagi.gain_dbi(Some(180.0), 10.0, 14.1);
        assert!((front - back - 20.0).abs() < 0.5);
        yagi.rotatable = true;
        assert_eq!(yagi.gain_dbi(Some(180.0), 10.0, 14.1), front);
    }

    #[test]
    fn a_small_loop_loses_most_on_the_low_bands() {
        let a = ant(
            AntennaModel::MagLoop {
                diameter_m: 1.0,
                height_m: 1.0,
            },
            Ground::Average,
        );
        let eff40 = mag_loop_efficiency_db(1.0, 7.1);
        let eff20 = mag_loop_efficiency_db(1.0, 14.1);
        assert!((-11.0..=-7.0).contains(&eff40), "{eff40}");
        assert!((-3.0..=-1.0).contains(&eff20), "{eff20}");
        assert!(a.gain_dbi(None, 10.0, 7.1) < a.gain_dbi(None, 10.0, 14.1));
    }

    #[test]
    fn unknown_headings_average_round_and_the_reference_is_flat() {
        let r = Antenna::default();
        assert_eq!(r.gain_dbi(None, 3.0, 1.8), 2.0);
        let yagi = ant(
            AntennaModel::Yagi {
                elements: 5,
                height_m: 20.0,
            },
            Ground::Average,
        );
        assert!(yagi.gain_dbi(None, 10.0, 14.1) < yagi.gain_dbi(Some(0.0), 10.0, 14.1) - 5.0);
    }

    #[test]
    fn nonsense_is_reported() {
        let a = ant(
            AntennaModel::Yagi {
                elements: 30,
                height_m: -2.0,
            },
            Ground::Average,
        );
        assert_eq!(a.problems().len(), 2);
        assert!(
            ant(AntennaModel::Dipole { height_m: 10.0 }, Ground::Wet)
                .problems()
                .is_empty()
        );
    }

    #[test]
    fn json_is_tagged_by_type() {
        let a: Antenna =
            serde_json::from_str(r#"{"model":{"type":"vertical"},"ground":"sea_water"}"#).unwrap();
        assert_eq!(
            a.model,
            AntennaModel::Vertical {
                base_m: 0.0,
                radials: Radials::Some
            }
        );
    }
}
