//! What a radio can do through Hamlib, and the controls that follow from it.
//!
//! Hamlib describes each radio model's abilities, and `rigctld` hands that description over in
//! answer to `\dump_caps`: which functions (noise blanker, lock…) and levels (preamp, power…)
//! can be read and set, the VFO operations, the RIT and XIT range, split, antennas, CTCSS
//! tones, and the frequency ranges the radio transmits on. [`parse_dump_caps`] reads that into
//! [`RigCaps`], and [`RigFeatures::from_caps`] turns it into the controls a client should show.
//! A control the radio doesn't have is simply not in [`RigFeatures`], so the same code serves
//! the FT-857, the K2 and every other radio Hamlib knows.
//!
//! Some radios can be told a setting but can't report it (the FT-857 can switch its dial lock
//! on, but can't say whether it is on). Each control says whether it can be `read`; one that
//! can't shows the value last set from the Shack Suite, marked as such, rather than claiming to
//! know the radio's state.
//!
//! Every control is set through one request, [`ControlRequest`]: an `id` such as `split`,
//! `rit`, `func.NB`, `level.PREAMP` or `band`, and a value. [`control_commands`] turns it into
//! `rigctld` commands, refusing anything the radio doesn't have.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::rig::Reply;
use crate::spot::BANDS;

/// A level as Hamlib describes it: `RFPOWER(0.05..1/0.01)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct LevelSpec {
    pub name: String,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    /// A fractional level (0 to 1, say) rather than a whole number.
    pub float: bool,
}

/// A frequency range the radio receives or transmits on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct FreqRange {
    pub start_hz: u64,
    pub end_hz: u64,
    pub modes: Vec<String>,
    pub antennas: Vec<String>,
    /// Full power on this range, in watts, where Hamlib knows it.
    pub high_power_w: Option<f64>,
}

/// What a radio model can do, as Hamlib's `dump_caps` describes it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct RigCaps {
    pub model_name: String,
    pub mfg_name: String,
    /// Hamlib's own version, as `rigctld` reports it.
    pub hamlib_version: String,
    pub backend_status: String,
    pub get_funcs: Vec<String>,
    pub set_funcs: Vec<String>,
    pub get_levels: Vec<LevelSpec>,
    pub set_levels: Vec<LevelSpec>,
    pub modes: Vec<String>,
    pub vfos: Vec<String>,
    pub vfo_ops: Vec<String>,
    /// The preamplifier's steps in dB (none: no preamp, or Hamlib doesn't list them).
    pub preamp_db: Vec<i32>,
    pub attenuator_db: Vec<i32>,
    /// AGC settings, as (Hamlib's number, name).
    pub agc_levels: Vec<(i32, String)>,
    pub max_rit_hz: u32,
    pub max_xit_hz: u32,
    pub ctcss_tones_hz: Vec<f64>,
    pub dcs_codes: Vec<u32>,
    pub tx_ranges: Vec<FreqRange>,
    pub rx_ranges: Vec<FreqRange>,
    /// The abilities Hamlib lists as `Can set Split VFO: Y`, as `set_split_vfo`: those it has.
    pub can: Vec<String>,
    /// Abilities Hamlib provides by emulation (`E`) rather than the radio doing them itself:
    /// split frequency on many radios, by switching VFOs. Also in `can`.
    pub emulated: Vec<String>,
}

impl RigCaps {
    pub fn can(&self, what: &str) -> bool {
        self.can.iter().any(|c| c == what)
    }

    /// The radio does it itself, rather than Hamlib emulating it.
    pub fn natively(&self, what: &str) -> bool {
        self.can(what) && !self.emulated.iter().any(|c| c == what)
    }

    fn get_level(&self, name: &str) -> Option<&LevelSpec> {
        self.get_levels.iter().find(|l| l.name == name)
    }

    fn set_level(&self, name: &str) -> Option<&LevelSpec> {
        self.set_levels.iter().find(|l| l.name == name)
    }

    fn gets_func(&self, name: &str) -> bool {
        self.get_funcs.iter().any(|f| f == name)
    }

    fn sets_func(&self, name: &str) -> bool {
        self.set_funcs.iter().any(|f| f == name)
    }

    /// Every antenna named in the frequency ranges (`ANT1`, `ANT2`), in order.
    pub fn antennas(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for r in self.tx_ranges.iter().chain(&self.rx_ranges) {
            for a in &r.antennas {
                if a.starts_with("ANT") && a[3..].parse::<u8>().is_ok() && !out.contains(a) {
                    out.push(a.clone());
                }
            }
        }
        out.sort_by_key(|a| a[3..].parse::<u8>().unwrap_or(0));
        out
    }
}

fn words(s: &str) -> Vec<String> {
    s.split_whitespace().map(str::to_owned).collect()
}

/// `-9.990kHz/+9.990kHz` → 9990.
fn max_offset_hz(s: &str) -> u32 {
    let top = s
        .rsplit('/')
        .next()
        .unwrap_or("")
        .trim()
        .trim_start_matches('+');
    let (number, scale) = if let Some(n) = top.strip_suffix("kHz") {
        (n, 1000.0)
    } else if let Some(n) = top.strip_suffix("Hz") {
        (n, 1.0)
    } else {
        (top, 1.0)
    };
    number
        .trim()
        .parse::<f64>()
        .map_or(0, |v| (v * scale).round().max(0.0) as u32)
}

/// `14dB 20dB` → [14, 20]; `None` → [].
fn db_steps(s: &str) -> Vec<i32> {
    s.split_whitespace()
        .filter_map(|w| w.strip_suffix("dB").and_then(|n| n.parse().ok()))
        .filter(|&n: &i32| n > 0)
        .collect()
}

/// `PREAMP(0..20/10) SQL(0.000000..1.000000/0.010000)`.
fn level_specs(s: &str) -> Vec<LevelSpec> {
    s.split_whitespace()
        .filter_map(|w| {
            let (name, rest) = w.split_once('(')?;
            let rest = rest.strip_suffix(')')?;
            let (range, step) = rest.split_once('/')?;
            let (min, max) = range.split_once("..")?;
            Some(LevelSpec {
                name: name.to_owned(),
                min: min.parse().ok()?,
                max: max.parse().ok()?,
                step: step.parse().ok()?,
                float: [min, max, step].iter().any(|n| n.contains('.')),
            })
        })
        .collect()
}

/// `\tKey: value` → ("Key", "value"), splitting at the first colon.
fn key_value(line: &str) -> Option<(&str, &str)> {
    let (k, v) = line.split_once(':')?;
    Some((k.trim(), v.trim()))
}

/// Reads Hamlib's `dump_caps` text (from `rigctl --dump-caps` or `rigctld`'s `\dump_caps`).
/// Lines it doesn't know are skipped, so newer Hamlib versions read as well as older ones.
pub fn parse_dump_caps(text: &str) -> RigCaps {
    let mut caps = RigCaps::default();
    // Which list of ranges the indented lines belong to, and the range being read.
    let mut in_tx: Option<bool> = None;
    let mut range: Option<FreqRange> = None;
    let finish = |caps: &mut RigCaps, range: &mut Option<FreqRange>, tx: Option<bool>| {
        if let (Some(r), Some(tx)) = (range.take(), tx) {
            let list = if tx {
                &mut caps.tx_ranges
            } else {
                &mut caps.rx_ranges
            };
            if !list.contains(&r) {
                list.push(r);
            }
        }
    };
    for line in text.lines() {
        let indented = line.starts_with(['\t', ' ']);
        if indented {
            if in_tx.is_none() {
                continue;
            }
            let t = line.trim();
            if let Some((lo, hi)) = t.split_once(" Hz - ") {
                finish(&mut caps, &mut range, in_tx);
                if let (Ok(lo), Ok(hi)) = (lo.trim().parse(), hi.trim_end_matches(" Hz").parse()) {
                    range = Some(FreqRange {
                        start_hz: lo,
                        end_hz: hi,
                        modes: Vec::new(),
                        antennas: Vec::new(),
                        high_power_w: None,
                    });
                }
            } else if let (Some(r), Some((k, v))) = (range.as_mut(), key_value(t)) {
                match k {
                    "Mode list" => r.modes = words(v),
                    "Antenna list" => r.antennas = words(v),
                    "Low power" => {
                        // "Low power: 10 W, High power: 100 W"
                        r.high_power_w = v
                            .split_once("High power:")
                            .and_then(|(_, h)| h.trim().trim_end_matches('W').trim().parse().ok());
                    }
                    _ => {}
                }
            }
            continue;
        }
        finish(&mut caps, &mut range, in_tx);
        in_tx = None;
        if line.starts_with("TX ranges #") && !line.contains("status") {
            in_tx = Some(true);
            continue;
        }
        if line.starts_with("RX ranges #") && !line.contains("status") {
            in_tx = Some(false);
            continue;
        }
        let Some((key, value)) = key_value(line) else {
            continue;
        };
        match key {
            "Model name" => caps.model_name = value.to_owned(),
            "Mfg name" => caps.mfg_name = value.to_owned(),
            "Hamlib version" => caps.hamlib_version = value.to_owned(),
            "Backend status" => caps.backend_status = value.to_owned(),
            "Max RIT" => caps.max_rit_hz = max_offset_hz(value),
            "Max XIT" => caps.max_xit_hz = max_offset_hz(value),
            "Preamp" => caps.preamp_db = db_steps(value),
            "Attenuator" => caps.attenuator_db = db_steps(value),
            "AGC levels" => {
                caps.agc_levels = value
                    .split_whitespace()
                    .filter_map(|w| {
                        let (n, name) = w.split_once('=')?;
                        Some((n.parse().ok()?, name.to_owned()))
                    })
                    .filter(|(_, name)| name != "NONE")
                    .collect();
            }
            "CTCSS" => {
                caps.ctcss_tones_hz = value
                    .split(" Hz")
                    .next()
                    .unwrap_or("")
                    .split_whitespace()
                    .filter_map(|t| t.parse().ok())
                    .collect();
            }
            "DCS" => {
                caps.dcs_codes = value
                    .split(',')
                    .next()
                    .unwrap_or("")
                    .split_whitespace()
                    .filter_map(|t| t.parse().ok())
                    .collect();
            }
            "Get functions" => caps.get_funcs = words(value),
            "Set functions" => caps.set_funcs = words(value),
            "Get level" => caps.get_levels = level_specs(value),
            "Set level" => caps.set_levels = level_specs(value),
            "Mode list" => caps.modes = words(value),
            "VFO list" => caps.vfos = words(value),
            "VFO Ops" => caps.vfo_ops = words(value),
            _ => {
                if let Some(what) = key.strip_prefix("Can ") {
                    let name = what.to_ascii_lowercase().replace(' ', "_");
                    match value {
                        "Y" => caps.can.push(name),
                        "E" => {
                            caps.can.push(name.clone());
                            caps.emulated.push(name);
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    finish(&mut caps, &mut range, in_tx);
    caps
}

// ------------------------------------------------------------------------------------------
// The controls a client shows

/// A choice in a list: what to send, and how to show it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

/// A numbered choice: a preamp or attenuator step, an AGC setting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct NumChoice {
    pub value: f64,
    pub label: String,
}

/// Where a control belongs on the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ControlGroup {
    Receive,
    Transmit,
    General,
}

/// An on/off function: noise blanker, lock, speech processor…
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct FuncFeature {
    /// The control's id: `func.NB`.
    pub id: String,
    pub label: String,
    pub group: ControlGroup,
    /// The radio reports it; otherwise only what was last set here is known.
    pub read: bool,
}

/// A level: a choice of steps (preamp, AGC) or a range (power, squelch).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct LevelFeature {
    /// The control's id: `level.PREAMP`.
    pub id: String,
    pub label: String,
    pub group: ControlGroup,
    pub read: bool,
    /// Steps to choose from; empty for a range.
    pub choices: Vec<NumChoice>,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    /// Show the range as a percentage (Hamlib's 0 to 1 levels).
    pub percent: bool,
    /// For power: the radio's full power in watts, where known, to show watts beside the
    /// percentage.
    pub full_scale_w: Option<f64>,
}

/// Split: receive on one VFO, transmit on the other.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct SplitFeature {
    /// The radio reports whether split is on.
    pub read: bool,
    /// The transmit frequency can be set (split offsets: up 1 kHz, up 5…).
    pub set_freq: bool,
    /// The radio reports the transmit frequency itself. Where Hamlib emulates it, by
    /// switching VFOs, it isn't read, which would flick the radio's VFOs every poll.
    pub read_freq: bool,
}

/// RIT or XIT: a receive (or transmit) offset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct OffsetFeature {
    pub max_hz: u32,
    /// The radio reports the offset.
    pub read: bool,
    /// It can be switched on and off on its own (the FT-857's RIT can; on the K2, Hamlib
    /// sets only the offset, so clearing it is zero).
    pub toggle: bool,
    pub toggle_read: bool,
}

/// Antenna selection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct AntennaFeature {
    /// `value` is the antenna's number, `1`, `2`…
    pub choices: Vec<Choice>,
    pub read: bool,
}

/// FM repeater operation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct FmFeature {
    pub shift: bool,
    pub shift_read: bool,
    pub offset: bool,
    pub offset_read: bool,
    /// CTCSS tones to choose from, in Hz.
    pub ctcss_tones_hz: Vec<f64>,
    pub ctcss_read: bool,
    pub dcs_codes: Vec<u32>,
    pub dcs_read: bool,
    /// Tone and squelch switches (`func.TONE`, `func.TSQL`, `func.CSQL`), as functions.
    pub funcs: Vec<FuncFeature>,
}

/// The controls a radio has, worked out from its Hamlib capabilities. Anything the radio
/// lacks is absent.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct RigFeatures {
    /// The radio's modes, for the mode list.
    pub modes: Vec<String>,
    /// VFOs that can be chosen directly (`VFOA`, `VFOB`).
    pub vfos: Vec<Choice>,
    /// VFO operations: swap, copy, A/B. Tuning an ATU, which transmits, is `tune` instead.
    pub vfo_ops: Vec<Choice>,
    pub split: Option<SplitFeature>,
    pub rit: Option<OffsetFeature>,
    pub xit: Option<OffsetFeature>,
    pub funcs: Vec<FuncFeature>,
    pub levels: Vec<LevelFeature>,
    pub antennas: Option<AntennaFeature>,
    /// The radio can start its antenna tuner (`vfo_op TUNE`). This transmits.
    pub tune: bool,
    /// Amateur bands the radio transmits on (or receives on, for a receiver), for band
    /// switching.
    pub bands: Vec<String>,
    pub fm: Option<FmFeature>,
}

/// The functions shown, in order: Hamlib's name, label, group.
const FUNCS: &[(&str, &str, ControlGroup)] = &[
    ("NB", "Noise blanker", ControlGroup::Receive),
    ("NB2", "Noise blanker 2", ControlGroup::Receive),
    ("NR", "Noise reduction", ControlGroup::Receive),
    ("ANF", "Auto notch", ControlGroup::Receive),
    ("MN", "Manual notch", ControlGroup::Receive),
    ("APF", "Audio peak filter", ControlGroup::Receive),
    ("ANL", "Noise limiter", ControlGroup::Receive),
    ("COMP", "Speech processor", ControlGroup::Transmit),
    ("VOX", "VOX", ControlGroup::Transmit),
    ("TUNER", "Antenna tuner", ControlGroup::Transmit),
    ("MON", "Monitor", ControlGroup::Transmit),
    ("LOCK", "Dial lock", ControlGroup::General),
];

/// The FM switches, shown with the repeater controls.
const FM_FUNCS: &[(&str, &str)] = &[
    ("TONE", "Tone (CTCSS encode)"),
    ("TSQL", "Tone squelch"),
    ("CSQL", "DCS squelch"),
];

/// The levels shown, in order: Hamlib's name, label, group. Hamlib's CW levels (keyer speed,
/// pitch) wait for the CW work.
const LEVELS: &[(&str, &str, ControlGroup)] = &[
    ("PREAMP", "Preamp", ControlGroup::Receive),
    ("ATT", "Attenuator", ControlGroup::Receive),
    ("AGC", "AGC", ControlGroup::Receive),
    ("AF", "Volume", ControlGroup::Receive),
    ("RF", "RF gain", ControlGroup::Receive),
    ("SQL", "Squelch", ControlGroup::Receive),
    ("RFPOWER", "Power", ControlGroup::Transmit),
    ("MICGAIN", "Mic gain", ControlGroup::Transmit),
];

fn agc_label(name: &str) -> String {
    match name {
        "OFF" => "Off".into(),
        "SUPERFAST" => "Very fast".into(),
        "FAST" => "Fast".into(),
        "MEDIUM" => "Medium".into(),
        "SLOW" => "Slow".into(),
        "AUTO" => "Auto".into(),
        "USER" => "User".into(),
        "LONG" => "Long".into(),
        "ON" => "On".into(),
        other => other.to_owned(),
    }
}

fn steps_db(steps: &[i32]) -> Vec<NumChoice> {
    std::iter::once(NumChoice {
        value: 0.0,
        label: "Off".into(),
    })
    .chain(steps.iter().map(|&d| NumChoice {
        value: f64::from(d),
        label: format!("{d} dB"),
    }))
    .collect()
}

fn vfo_label(vfo: &str) -> String {
    match vfo.strip_prefix("VFO") {
        Some(letter) if !letter.is_empty() => format!("VFO {letter}"),
        _ => vfo.to_owned(),
    }
}

impl RigFeatures {
    pub fn from_caps(caps: &RigCaps) -> Self {
        let vfos: Vec<Choice> = if caps.can("set_vfo") {
            caps.vfos
                .iter()
                .filter(|v| matches!(v.as_str(), "VFOA" | "VFOB" | "VFOC" | "Main" | "Sub"))
                .map(|v| Choice {
                    value: v.clone(),
                    label: vfo_label(v),
                })
                .collect()
        } else {
            Vec::new()
        };
        let vfos = if vfos.len() >= 2 { vfos } else { Vec::new() };

        let ops = [
            ("TOGGLE", "A / B"),
            ("XCHG", "Swap A and B"),
            ("CPY", "A to B"),
        ];
        let vfo_ops = ops
            .iter()
            .filter(|(op, _)| caps.vfo_ops.iter().any(|o| o == op))
            .map(|(op, label)| Choice {
                value: (*op).into(),
                label: (*label).into(),
            })
            .collect();

        let split = caps.can("set_split_vfo").then(|| SplitFeature {
            read: caps.can("get_split_vfo"),
            set_freq: caps.can("set_split_freq"),
            read_freq: caps.natively("get_split_freq"),
        });

        let offset = |what: &str, max: u32, func: &str| {
            (caps.can(&format!("set_{what}")) && max > 0).then(|| OffsetFeature {
                max_hz: max,
                read: caps.can(&format!("get_{what}")),
                toggle: caps.can("set_func") && caps.sets_func(func),
                toggle_read: caps.can("get_func") && caps.gets_func(func),
            })
        };
        let rit = offset("rit", caps.max_rit_hz, "RIT");
        let xit = offset("xit", caps.max_xit_hz, "XIT");

        let func = |name: &str, label: &str, group: ControlGroup| {
            (caps.can("set_func") && caps.sets_func(name)).then(|| FuncFeature {
                id: format!("func.{name}"),
                label: label.to_owned(),
                group,
                read: caps.can("get_func") && caps.gets_func(name),
            })
        };
        let funcs = FUNCS
            .iter()
            .filter_map(|(name, label, group)| func(name, label, *group))
            .collect();

        let full_power = caps
            .tx_ranges
            .iter()
            .filter_map(|r| r.high_power_w)
            .fold(None, |m: Option<f64>, w| Some(m.map_or(w, |m| m.max(w))));
        let levels = LEVELS
            .iter()
            .filter_map(|(name, label, group)| {
                if !caps.can("set_level") {
                    return None;
                }
                let spec = caps.set_level(name)?;
                let read = caps.can("get_level") && caps.get_level(name).is_some();
                let (choices, percent) = match *name {
                    "PREAMP" => (steps_db(&caps.preamp_db), false),
                    "ATT" => (steps_db(&caps.attenuator_db), false),
                    "AGC" => (
                        caps.agc_levels
                            .iter()
                            .map(|(n, name)| NumChoice {
                                value: f64::from(*n),
                                label: agc_label(name),
                            })
                            .collect(),
                        false,
                    ),
                    _ => (Vec::new(), spec.float),
                };
                // A stepped level with no steps listed (Hamlib doesn't know the radio's
                // preamp or AGC settings) can't be offered.
                if matches!(*name, "PREAMP" | "ATT" | "AGC") && choices.len() < 2 {
                    return None;
                }
                // Hamlib often gives fractional levels as 0..0: they run 0 to 1.
                let (min, max, step) = if spec.max > spec.min {
                    (spec.min, spec.max, spec.step)
                } else if spec.float {
                    (0.0, 1.0, 0.01)
                } else if choices.is_empty() {
                    return None;
                } else {
                    (0.0, 0.0, 0.0)
                };
                let step = if step > 0.0 {
                    step
                } else if spec.float {
                    0.01
                } else {
                    1.0
                };
                Some(LevelFeature {
                    id: format!("level.{name}"),
                    label: (*label).to_owned(),
                    group: *group,
                    read,
                    choices,
                    min,
                    max,
                    step,
                    percent,
                    full_scale_w: if *name == "RFPOWER" { full_power } else { None },
                })
            })
            .collect();

        let antennas = caps.antennas();
        let antennas = (caps.can("set_ant") && antennas.len() >= 2).then(|| AntennaFeature {
            choices: antennas
                .iter()
                .map(|a| Choice {
                    value: a[3..].to_owned(),
                    label: format!("ANT {}", &a[3..]),
                })
                .collect(),
            read: caps.can("get_ant"),
        });

        let ranges = if caps.tx_ranges.is_empty() {
            &caps.rx_ranges
        } else {
            &caps.tx_ranges
        };
        let bands = BANDS
            .iter()
            .filter(|(_, lo, hi)| {
                let (lo, hi) = ((lo * 1000.0) as u64, (hi * 1000.0) as u64);
                ranges.iter().any(|r| r.start_hz <= hi && r.end_hz >= lo)
            })
            .map(|(name, _, _)| (*name).to_owned())
            .collect();

        let has_fm = caps.modes.iter().any(|m| m == "FM");
        let fm = has_fm
            .then(|| FmFeature {
                shift: caps.can("set_repeater_duplex"),
                shift_read: caps.can("get_repeater_duplex"),
                offset: caps.can("set_repeater_offset"),
                offset_read: caps.can("get_repeater_offset"),
                ctcss_tones_hz: if caps.can("set_ctcss") {
                    caps.ctcss_tones_hz.clone()
                } else {
                    Vec::new()
                },
                ctcss_read: caps.can("get_ctcss"),
                dcs_codes: if caps.can("set_dcs") {
                    caps.dcs_codes.clone()
                } else {
                    Vec::new()
                },
                dcs_read: caps.can("get_dcs"),
                funcs: FM_FUNCS
                    .iter()
                    .filter_map(|(name, label)| func(name, label, ControlGroup::General))
                    .collect(),
            })
            .filter(|f| {
                f.shift
                    || f.offset
                    || !f.ctcss_tones_hz.is_empty()
                    || !f.dcs_codes.is_empty()
                    || !f.funcs.is_empty()
            });

        Self {
            modes: caps.modes.clone(),
            vfos,
            vfo_ops,
            split,
            rit,
            xit,
            funcs,
            levels,
            antennas,
            tune: caps.vfo_ops.iter().any(|o| o == "TUNE"),
            bands,
            fm,
        }
    }

    fn func(&self, id: &str) -> Option<&FuncFeature> {
        self.funcs
            .iter()
            .chain(self.fm.iter().flat_map(|f| &f.funcs))
            .find(|f| f.id == id)
    }

    fn level(&self, id: &str) -> Option<&LevelFeature> {
        self.levels.iter().find(|l| l.id == id)
    }
}

// ------------------------------------------------------------------------------------------
// Setting and reading the controls

/// A control's value as last known. `read` says whether it came from the radio; otherwise it
/// is what the Shack Suite last set (the radio can't report it, and it may since have been
/// changed on the radio's front panel).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct RigSetting {
    pub value: Option<f64>,
    pub text: Option<String>,
    pub read: bool,
}

impl RigSetting {
    fn num(value: f64, read: bool) -> Self {
        Self {
            value: Some(value),
            text: None,
            read,
        }
    }

    fn text(text: &str, read: bool) -> Self {
        Self {
            value: None,
            text: Some(text.to_owned()),
            read,
        }
    }
}

/// A request to change one control.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ControlRequest {
    /// Which control:
    ///
    /// - `vfo` (text `VFOA`, `VFOB`), `vfo_op` (text `TOGGLE`, `XCHG`, `CPY`, `TUNE`)
    /// - `split` (0 or 1), `split_offset` (hertz above the receive frequency; turns split on),
    ///   `split_freq` (the transmit frequency in hertz; turns split on)
    /// - `rit`, `xit` (offset in hertz; 0 clears it), `rit_on`, `xit_on` (0 or 1)
    /// - `func.NB` and the like (0 or 1), `level.PREAMP` and the like (the level's value)
    /// - `ant` (the antenna's number), `band` (text: `20m`)
    /// - `rptr_shift` (text `+`, `-` or `none`), `rptr_offs` (hertz), `ctcss_tone`,
    ///   `ctcss_sql` (hertz; 0 for none), `dcs_code`, `dcs_sql` (the code; 0 for none)
    pub id: String,
    pub value: Option<f64>,
    pub text: Option<String>,
}

/// What [`control_commands`] needs to know of the radio's state.
#[derive(Debug, Clone, Default)]
pub struct ControlContext {
    pub freq_hz: Option<u64>,
    pub vfo: Option<String>,
    /// Whether RIT (or XIT) is known to be on.
    pub rit_on: Option<bool>,
    pub xit_on: Option<bool>,
}

/// The other VFO: the one split transmits on.
fn tx_vfo(current: Option<&str>) -> &'static str {
    match current {
        Some("VFOB") => "VFOA",
        Some("Sub") => "Main",
        Some("Main") => "Sub",
        _ => "VFOB",
    }
}

/// A level's value as `rigctld` wants it: whole numbers for whole-number levels.
fn level_value(spec: &LevelFeature, v: f64) -> String {
    let fractional = spec.percent || (spec.step > 0.0 && spec.step.fract() != 0.0);
    if fractional {
        format!("{:.3}", v.clamp(0.0, 1.0f64.max(spec.max)))
    } else {
        format!("{}", v.round() as i64)
    }
}

fn need_value(req: &ControlRequest) -> Result<f64, String> {
    req.value
        .filter(|v| v.is_finite())
        .ok_or_else(|| format!("{} needs a value", req.id))
}

fn need_text(req: &ControlRequest) -> Result<&str, String> {
    req.text
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .ok_or_else(|| format!("{} needs a value", req.id))
}

fn on_off(v: f64) -> u8 {
    u8::from(v != 0.0)
}

/// The `rigctld` commands for a control request, in order. A control the radio doesn't have
/// is refused with a reason in words. `band` isn't handled here: it needs the band memory
/// (see [`band_default`]).
pub fn control_commands(
    req: &ControlRequest,
    features: &RigFeatures,
    cx: &ControlContext,
) -> Result<Vec<String>, String> {
    let missing = || format!("this radio has no {} control through Hamlib", req.id);
    let id = req.id.as_str();
    Ok(match id {
        "vfo" => {
            let vfo = need_text(req)?;
            if !features.vfos.iter().any(|v| v.value == vfo) {
                return Err(missing());
            }
            vec![format!("set_vfo {vfo}")]
        }
        "vfo_op" => {
            let op = need_text(req)?.to_ascii_uppercase();
            let known =
                features.vfo_ops.iter().any(|o| o.value == op) || (op == "TUNE" && features.tune);
            if !known {
                return Err(format!("this radio has no {op} operation through Hamlib"));
            }
            vec![format!("vfo_op {op}")]
        }
        "split" => {
            features.split.as_ref().ok_or_else(missing)?;
            let on = on_off(need_value(req)?);
            vec![format!("set_split_vfo {on} {}", tx_vfo(cx.vfo.as_deref()))]
        }
        "split_offset" | "split_freq" => {
            let split = features.split.as_ref().ok_or_else(missing)?;
            if !split.set_freq {
                return Err("this radio can't be given a transmit frequency through Hamlib".into());
            }
            let v = need_value(req)?;
            let tx = if id == "split_offset" {
                let rx = cx.freq_hz.ok_or("the radio's frequency isn't known yet")?;
                rx as f64 + v
            } else {
                v
            };
            if !(30_000.0..=10e9).contains(&tx) {
                return Err("that transmit frequency is out of range".into());
            }
            vec![
                format!("set_split_vfo 1 {}", tx_vfo(cx.vfo.as_deref())),
                format!("set_split_freq {}", tx.round() as u64),
            ]
        }
        "rit" | "xit" => {
            let f = if id == "rit" {
                &features.rit
            } else {
                &features.xit
            };
            let f = f.as_ref().ok_or_else(missing)?;
            let hz = need_value(req)?.round() as i64;
            let max = i64::from(f.max_hz);
            let hz = hz.clamp(-max, max);
            let mut out = vec![format!("set_{id} {hz}")];
            let on = if id == "rit" { cx.rit_on } else { cx.xit_on };
            // An offset is no use switched off: switch it on where that is separate.
            if hz != 0 && f.toggle && on != Some(true) {
                out.push(format!("set_func {} 1", id.to_ascii_uppercase()));
            }
            out
        }
        "rit_on" | "xit_on" => {
            let name = &id[..3];
            let f = if name == "rit" {
                &features.rit
            } else {
                &features.xit
            };
            if !f.as_ref().is_some_and(|f| f.toggle) {
                return Err(missing());
            }
            vec![format!(
                "set_func {} {}",
                name.to_ascii_uppercase(),
                on_off(need_value(req)?)
            )]
        }
        "ant" => {
            let a = features.antennas.as_ref().ok_or_else(missing)?;
            let n = need_value(req)?.round() as i64;
            if !a.choices.iter().any(|c| c.value == n.to_string()) {
                return Err(format!("this radio has no antenna {n}"));
            }
            vec![format!("set_ant {n} 0")]
        }
        "rptr_shift" => {
            if !features.fm.as_ref().is_some_and(|f| f.shift) {
                return Err(missing());
            }
            let shift = match need_text(req)? {
                "+" | "plus" => "+",
                "-" | "minus" => "-",
                "none" | "0" | "simplex" => "0",
                other => return Err(format!("the repeater shift is +, - or none, not {other}")),
            };
            vec![format!("set_rptr_shift {shift}")]
        }
        "rptr_offs" => {
            if !features.fm.as_ref().is_some_and(|f| f.offset) {
                return Err(missing());
            }
            let hz = need_value(req)?.round().clamp(0.0, 100e6) as u64;
            vec![format!("set_rptr_offs {hz}")]
        }
        "ctcss_tone" | "ctcss_sql" => {
            let fm = features.fm.as_ref().ok_or_else(missing)?;
            if fm.ctcss_tones_hz.is_empty() {
                return Err(missing());
            }
            let hz = need_value(req)?;
            if hz != 0.0 && !fm.ctcss_tones_hz.iter().any(|t| (t - hz).abs() < 0.05) {
                return Err(format!("{hz} Hz isn't one of this radio's CTCSS tones"));
            }
            // Hamlib counts tones in tenths of a hertz.
            vec![format!("set_{id} {}", (hz * 10.0).round() as u32)]
        }
        "dcs_code" | "dcs_sql" => {
            let fm = features.fm.as_ref().ok_or_else(missing)?;
            let code = need_value(req)?.round() as u32;
            if code != 0 && !fm.dcs_codes.contains(&code) {
                return Err(format!("{code} isn't one of this radio's DCS codes"));
            }
            if fm.dcs_codes.is_empty() {
                return Err(missing());
            }
            vec![format!("set_{id} {code}")]
        }
        _ => {
            if let Some(name) = id.strip_prefix("func.") {
                features.func(id).ok_or_else(missing)?;
                vec![format!("set_func {name} {}", on_off(need_value(req)?))]
            } else if let Some(name) = id.strip_prefix("level.") {
                let spec = features.level(id).ok_or_else(missing)?;
                let v = need_value(req)?;
                if !spec.choices.is_empty() && !spec.choices.iter().any(|c| c.value == v) {
                    return Err(format!("{v} isn't one of the {} settings", spec.label));
                }
                let v = if spec.choices.is_empty() {
                    v.clamp(spec.min, spec.max)
                } else {
                    v
                };
                vec![format!("set_level {name} {}", level_value(spec, v))]
            } else {
                return Err(format!("there is no control called {id}"));
            }
        }
    })
}

/// What setting a control leaves known, for controls the radio can't report: the values to
/// remember as set here. `split_offset` leaves split on and the transmit frequency.
pub fn settings_after(req: &ControlRequest, cx: &ControlContext) -> Vec<(String, RigSetting)> {
    let v = req.value.unwrap_or(0.0);
    match req.id.as_str() {
        "split" => vec![("split".into(), RigSetting::num(f64::from(on_off(v)), false))],
        "split_offset" | "split_freq" => {
            let tx = if req.id == "split_offset" {
                cx.freq_hz.map_or(v, |f| f as f64 + v)
            } else {
                v
            };
            vec![
                ("split".into(), RigSetting::num(1.0, false)),
                ("split_freq".into(), RigSetting::num(tx.round(), false)),
            ]
        }
        "rit" | "xit" => {
            let mut out = vec![(req.id.clone(), RigSetting::num(v.round(), false))];
            if v != 0.0 {
                out.push((format!("{}_on", req.id), RigSetting::num(1.0, false)));
            }
            out
        }
        "rptr_shift" | "vfo" | "vfo_op" | "band" => req
            .text
            .as_deref()
            .filter(|_| req.id == "rptr_shift")
            .map(|t| vec![(req.id.clone(), RigSetting::text(t.trim(), false))])
            .unwrap_or_default(),
        id if id.starts_with("func.") || id.ends_with("_on") => {
            vec![(req.id.clone(), RigSetting::num(f64::from(on_off(v)), false))]
        }
        _ => vec![(req.id.clone(), RigSetting::num(v, false))],
    }
}

/// The controls to read from the radio between the regular reads, as (control id, `rigctld`
/// command). Only those the radio reports; the rest keep what was set here.
pub fn readers(features: &RigFeatures) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut add = |id: &str, cmd: String| out.push((id.to_owned(), cmd));
    if let Some(s) = &features.split {
        if s.read {
            add("split", "get_split_vfo".into());
        }
        if s.read_freq {
            add("split_freq", "get_split_freq".into());
        }
    }
    for (name, f) in [("rit", &features.rit), ("xit", &features.xit)] {
        if let Some(f) = f {
            if f.read {
                add(name, format!("get_{name}"));
            }
            if f.toggle_read {
                add(
                    &format!("{name}_on"),
                    format!("get_func {}", name.to_ascii_uppercase()),
                );
            }
        }
    }
    let fm_funcs = features.fm.iter().flat_map(|f| &f.funcs);
    for f in features.funcs.iter().chain(fm_funcs) {
        if f.read {
            add(&f.id, format!("get_func {}", &f.id[5..]));
        }
    }
    for l in &features.levels {
        if l.read {
            add(&l.id, format!("get_level {}", &l.id[6..]));
        }
    }
    if features.antennas.as_ref().is_some_and(|a| a.read) {
        add("ant", "get_ant 0".into());
    }
    if let Some(fm) = &features.fm {
        if fm.shift && fm.shift_read {
            add("rptr_shift", "get_rptr_shift".into());
        }
        if fm.offset && fm.offset_read {
            add("rptr_offs", "get_rptr_offs".into());
        }
        if !fm.ctcss_tones_hz.is_empty() && fm.ctcss_read {
            add("ctcss_tone", "get_ctcss_tone".into());
            add("ctcss_sql", "get_ctcss_sql".into());
        }
        if !fm.dcs_codes.is_empty() && fm.dcs_read {
            add("dcs_code", "get_dcs_code".into());
            add("dcs_sql", "get_dcs_sql".into());
        }
    }
    out
}

/// Reads one control's answer (from a command given by [`readers`]) into the settings it
/// carries: `get_split_vfo` gives both `split` and `tx_vfo`.
pub fn read_setting(id: &str, reply: &Reply) -> Vec<(String, RigSetting)> {
    let first = reply.value().unwrap_or("");
    let num = |s: &str| s.trim().parse::<f64>().ok();
    match id {
        "split" => {
            let mut out = Vec::new();
            if let Some(on) = reply.get("Split").and_then(num) {
                out.push(("split".into(), RigSetting::num(f64::from(on != 0.0), true)));
            }
            if let Some(vfo) = reply
                .get("TX VFO")
                .filter(|v| !v.is_empty() && *v != "None")
            {
                out.push(("tx_vfo".into(), RigSetting::text(vfo, true)));
            }
            out
        }
        "ant" => {
            let current = reply.get("AntCurr").unwrap_or(first).trim();
            current
                .strip_prefix("ANT")
                .and_then(|n| n.parse::<f64>().ok())
                .map(|n| vec![("ant".into(), RigSetting::num(n, true))])
                .unwrap_or_default()
        }
        "rptr_shift" => {
            let shift = match first.trim() {
                "+" => "+",
                "-" => "-",
                _ => "none",
            };
            vec![("rptr_shift".into(), RigSetting::text(shift, true))]
        }
        "ctcss_tone" | "ctcss_sql" => num(first)
            .map(|t| vec![(id.to_owned(), RigSetting::num(t / 10.0, true))])
            .unwrap_or_default(),
        _ => num(first)
            .map(|v| {
                let v = if id.starts_with("func.") || id.ends_with("_on") {
                    f64::from(v != 0.0)
                } else {
                    v
                };
                vec![(id.to_owned(), RigSetting::num(v, true))]
            })
            .unwrap_or_default(),
    }
}

/// The settings map sent to clients, keyed by control id.
pub type RigSettingsMap = BTreeMap<String, RigSetting>;

/// Where a band switch goes when the radio hasn't been on that band yet: a usual frequency and
/// mode. Phone frequencies on most bands, CW on 30 m and below 160 m's phone segment.
pub fn band_default(band: &str) -> Option<(u64, &'static str)> {
    Some(match band {
        "2190m" => (136_000, "CW"),
        "630m" => (475_000, "CW"),
        "160m" => (1_840_000, "LSB"),
        "80m" => (3_700_000, "LSB"),
        "60m" => (5_357_000, "USB"),
        "40m" => (7_100_000, "LSB"),
        "30m" => (10_120_000, "CW"),
        "20m" => (14_200_000, "USB"),
        "17m" => (18_130_000, "USB"),
        "15m" => (21_250_000, "USB"),
        "12m" => (24_940_000, "USB"),
        "10m" => (28_500_000, "USB"),
        "6m" => (50_150_000, "USB"),
        "4m" => (70_200_000, "USB"),
        "2m" => (144_300_000, "USB"),
        "1.25m" => (222_100_000, "USB"),
        "70cm" => (432_200_000, "USB"),
        "33cm" => (903_100_000, "USB"),
        "23cm" => (1_296_200_000, "USB"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rig::parse_reply;

    /// Hamlib 4.7.2's `dump_caps` for the FT-857, cut down to the lines that matter.
    const FT857: &str = "Caps dump for model: 1022
Model name:\tFT-857
Mfg name:\tYaesu
Hamlib version:\tHamlib 4.7.2 from indeterminate source revision. 64-bit
Backend status:\tStable
Max RIT: -9.990kHz/+9.990kHz
Max XIT: -0.0kHz/+0.0kHz
Preamp: None
Attenuator: None
AGC levels: 9=NONE
CTCSS: 67.0 69.3 71.9 88.5 254.1 Hz, 5 tones
DCS: 23 25 26 754, 4 codes
Get functions:
Set functions: TONE TSQL LOCK RIT CSQL
Get level: RFPOWER(0.019608..1.000000/0.003922) STRENGTH(0..60/0) RFPOWER_METER_WATTS(0.000000..100.000000/0.003922)
Set level: BAND_SELECT(0..16/1)
Mode list: AM CW USB LSB RTTY FM WFM CWR PKTUSB
VFO list: VFOA VFOB
VFO Ops: TOGGLE
TX ranges #1 for ITU1:
\t1810000 Hz - 2000000 Hz
\t\tVFO list: VFOA VFOB
\t\tMode list: AM CW USB LSB RTTY FM PKTUSB
\t\tAntenna list: ANT_NONE
\t\tLow power: 10 W, High power: 100 W
\t7000000 Hz - 7200000 Hz
\t\tMode list: AM CW USB LSB RTTY FM PKTUSB
\t\tLow power: 10 W, High power: 100 W
\t144000000 Hz - 146000000 Hz
\t\tMode list: AM CW USB LSB RTTY FM PKTUSB
\t\tLow power: 5 W, High power: 50 W
RX ranges #1 for TBD:
\t100000 Hz - 56000000 Hz
\t\tVFO list:
\t\tMode list: AM CW USB LSB RTTY FM CWR PKTUSB
TX ranges #2 for TBD:
\t3500000 Hz - 4000000 Hz
\t\tMode list: AM CW USB LSB RTTY FM PKTUSB
TX ranges #1 status for ITU1:\tOK (0)
Can set VFO:\tY
Can get VFO:\tY
Can set Repeater Duplex:\tY
Can get Repeater Duplex:\tN
Can set Repeater Offset:\tY
Can set Split Freq:\tE
Can get Split Freq:\tE
Can set Split VFO:\tY
Can get Split VFO:\tY
Can set RIT:\tY
Can get RIT:\tN
Can set CTCSS:\tY
Can set DCS:\tY
Can get Ant:\tN
Can set Func:\tY
Can get Func:\tN
Can set Level:\tN
Can get Level:\tY
";

    /// Hamlib 4.7.2's `dump_caps` for the Elecraft K2, cut down.
    const K2: &str = "Model name:\tK2
Mfg name:\tElecraft
Max RIT: -9.990kHz/+9.990kHz
Max XIT: -9.990kHz/+9.990kHz
Preamp: 14dB
Attenuator: 10dB
AGC levels: 9=NONE
CTCSS: None
DCS: None
Get functions: NB LOCK
Set functions: NB LOCK
Get level: PREAMP(0..20/10) ATT(0..10/10) SQL(0.000000..1.000000/0.010000) RFPOWER(0.050000..1.000000/0.010000) KEYSPD(8..50/1) AGC(0..0/0) STRENGTH(0..60/0)
Set level: PREAMP(0..20/10) ATT(0..10/10) SQL(0.000000..1.000000/0.010000) RFPOWER(0.050000..1.000000/0.010000) KEYSPD(8..50/1) AGC(0..0/0)
Mode list:  CW USB LSB CWR PKTLSB PKTUSB
VFO list: VFOA VFOB
VFO Ops: UP DOWN TUNE
TX ranges #1 for ITU1:
\t14000000 Hz - 14350000 Hz
\t\tMode list: CW USB LSB
\t\tAntenna list: ANT1 ANT2
\t\tLow power: 0.01 W, High power: 15 W
\t28000000 Hz - 29700000 Hz
\t\tAntenna list: ANT1 ANT2
\t\tLow power: 0.01 W, High power: 15 W
Can set Frequency:\tY
Can set VFO:\tY
Can get VFO:\tY
Can set Split Freq:\tE
Can get Split Freq:\tE
Can set Split VFO:\tY
Can get Split VFO:\tY
Can set RIT:\tY
Can get RIT:\tY
Can set XIT:\tY
Can get XIT:\tY
Can get Ant:\tY
Can set Ant:\tY
Can set Func:\tY
Can get Func:\tY
Can set Level:\tY
Can get Level:\tY
";

    #[test]
    fn reads_the_ft857() {
        let caps = parse_dump_caps(FT857);
        assert_eq!(caps.model_name, "FT-857");
        assert!(caps.hamlib_version.starts_with("Hamlib 4.7.2"));
        assert_eq!((caps.max_rit_hz, caps.max_xit_hz), (9990, 0));
        assert!(caps.preamp_db.is_empty() && caps.agc_levels.is_empty());
        assert_eq!(caps.ctcss_tones_hz, vec![67.0, 69.3, 71.9, 88.5, 254.1]);
        assert_eq!(caps.dcs_codes, vec![23, 25, 26, 754]);
        assert!(caps.get_funcs.is_empty());
        assert_eq!(caps.set_funcs, ["TONE", "TSQL", "LOCK", "RIT", "CSQL"]);
        assert_eq!(caps.get_levels[0].name, "RFPOWER");
        assert!(caps.get_levels[0].float && !caps.get_levels[1].float);
        assert_eq!(
            caps.vfos,
            ["VFOA", "VFOB"],
            "the top-level VFO list, not a range's"
        );
        assert_eq!(caps.tx_ranges.len(), 4);
        assert_eq!(caps.tx_ranges[0].high_power_w, Some(100.0));
        assert_eq!(caps.rx_ranges.len(), 1);
        assert!(caps.can("set_split_freq") && !caps.natively("get_split_freq"));
        assert!(caps.can("get_split_vfo") && !caps.can("get_rit"));
        assert!(caps.can("set_repeater_duplex") && !caps.can("get_repeater_duplex"));
    }

    #[test]
    fn ft857_controls() {
        let f = RigFeatures::from_caps(&parse_dump_caps(FT857));
        assert_eq!(f.vfos.len(), 2);
        assert_eq!(f.vfo_ops[0].value, "TOGGLE");
        assert!(!f.tune);
        let split = f.split.clone().unwrap();
        assert!(split.read && split.set_freq && !split.read_freq);
        let rit = f.rit.clone().unwrap();
        assert!(rit.toggle && !rit.read && !rit.toggle_read && rit.max_hz == 9990);
        assert!(f.xit.is_none());
        // Lock can be set but not read; TONE and the like go with FM.
        assert_eq!(f.funcs.len(), 1);
        assert_eq!(
            (f.funcs[0].id.as_str(), f.funcs[0].read),
            ("func.LOCK", false)
        );
        assert!(f.levels.is_empty(), "nothing settable in 4.7.2");
        assert!(f.antennas.is_none());
        assert_eq!(f.bands, ["160m", "80m", "40m", "2m"]);
        let fm = f.fm.clone().unwrap();
        assert!(fm.shift && !fm.shift_read && fm.offset);
        assert_eq!(fm.funcs.len(), 3);
        assert_eq!(fm.ctcss_tones_hz.len(), 5);
        let readers = readers(&f);
        assert_eq!(
            readers,
            vec![("split".to_owned(), "get_split_vfo".to_owned())],
            "only split can be read back"
        );
    }

    #[test]
    fn k2_controls() {
        let caps = parse_dump_caps(K2);
        assert_eq!(caps.preamp_db, vec![14]);
        assert_eq!(caps.antennas(), ["ANT1", "ANT2"]);
        let f = RigFeatures::from_caps(&caps);
        assert!(f.tune, "the K2's ATU");
        assert!(f.vfo_ops.is_empty(), "UP and DOWN aren't shown");
        let rit = f.rit.clone().unwrap();
        assert!(rit.read && !rit.toggle);
        assert!(f.xit.as_ref().is_some_and(|x| x.read));
        let ids: Vec<&str> = f.funcs.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, ["func.NB", "func.LOCK"]);
        let levels: Vec<&str> = f.levels.iter().map(|l| l.id.as_str()).collect();
        // No AGC: Hamlib lists none of the K2's AGC settings. No keyer speed yet.
        assert_eq!(
            levels,
            ["level.PREAMP", "level.ATT", "level.SQL", "level.RFPOWER"]
        );
        let preamp = &f.levels[0];
        assert_eq!(
            preamp.choices.iter().map(|c| c.value).collect::<Vec<_>>(),
            [0.0, 14.0]
        );
        let power = &f.levels[3];
        assert!(power.percent && power.min == 0.05 && power.full_scale_w == Some(15.0));
        assert_eq!(f.antennas.as_ref().unwrap().choices[1].label, "ANT 2");
        assert_eq!(f.bands, ["20m", "10m"]);
        assert!(f.fm.is_none());
        let ids: Vec<String> = readers(&f).into_iter().map(|(id, _)| id).collect();
        assert_eq!(
            ids,
            [
                "split",
                "rit",
                "xit",
                "func.NB",
                "func.LOCK",
                "level.PREAMP",
                "level.ATT",
                "level.SQL",
                "level.RFPOWER",
                "ant"
            ]
        );
    }

    fn req(id: &str, value: Option<f64>, text: Option<&str>) -> ControlRequest {
        ControlRequest {
            id: id.into(),
            value,
            text: text.map(str::to_owned),
        }
    }

    #[test]
    fn commands_for_controls() {
        let ft = RigFeatures::from_caps(&parse_dump_caps(FT857));
        let k2 = RigFeatures::from_caps(&parse_dump_caps(K2));
        let cx = ControlContext {
            freq_hz: Some(14_195_000),
            vfo: Some("VFOA".into()),
            ..ControlContext::default()
        };
        let run = |f: &RigFeatures, id: &str, v: Option<f64>, t: Option<&str>| {
            control_commands(&req(id, v, t), f, &cx)
        };
        assert_eq!(
            run(&ft, "split_offset", Some(5000.0), None).unwrap(),
            ["set_split_vfo 1 VFOB", "set_split_freq 14200000"]
        );
        assert_eq!(
            run(&ft, "split", Some(0.0), None).unwrap(),
            ["set_split_vfo 0 VFOB"]
        );
        assert_eq!(
            run(&ft, "rit", Some(120.0), None).unwrap(),
            ["set_rit 120", "set_func RIT 1"],
            "an offset switches RIT on where that is separate"
        );
        assert_eq!(run(&ft, "rit", Some(0.0), None).unwrap(), ["set_rit 0"]);
        assert_eq!(
            run(&k2, "rit", Some(20000.0), None).unwrap(),
            ["set_rit 9990"]
        );
        assert!(run(&k2, "rit_on", Some(1.0), None).is_err());
        assert!(run(&ft, "xit", Some(100.0), None).is_err());
        assert_eq!(
            run(&ft, "func.LOCK", Some(1.0), None).unwrap(),
            ["set_func LOCK 1"]
        );
        assert_eq!(
            run(&ft, "func.TSQL", Some(1.0), None).unwrap(),
            ["set_func TSQL 1"]
        );
        assert!(run(&ft, "func.NB", Some(1.0), None).is_err());
        assert_eq!(
            run(&k2, "level.PREAMP", Some(14.0), None).unwrap(),
            ["set_level PREAMP 14"]
        );
        assert!(run(&k2, "level.PREAMP", Some(10.0), None).is_err());
        assert_eq!(
            run(&k2, "level.RFPOWER", Some(0.5), None).unwrap(),
            ["set_level RFPOWER 0.500"]
        );
        assert_eq!(
            run(&k2, "level.RFPOWER", Some(0.0), None).unwrap(),
            ["set_level RFPOWER 0.050"],
            "kept within the radio's range"
        );
        assert_eq!(run(&k2, "ant", Some(2.0), None).unwrap(), ["set_ant 2 0"]);
        assert!(run(&k2, "ant", Some(3.0), None).is_err());
        assert_eq!(
            run(&k2, "vfo_op", None, Some("tune")).unwrap(),
            ["vfo_op TUNE"]
        );
        assert!(run(&ft, "vfo_op", None, Some("TUNE")).is_err());
        assert_eq!(
            run(&ft, "vfo", None, Some("VFOB")).unwrap(),
            ["set_vfo VFOB"]
        );
        assert_eq!(
            run(&ft, "rptr_shift", None, Some("-")).unwrap(),
            ["set_rptr_shift -"]
        );
        assert_eq!(
            run(&ft, "ctcss_tone", Some(88.5), None).unwrap(),
            ["set_ctcss_tone 885"]
        );
        assert!(run(&ft, "ctcss_tone", Some(88.0), None).is_err());
        assert_eq!(
            run(&ft, "dcs_code", Some(23.0), None).unwrap(),
            ["set_dcs_code 23"]
        );
        assert!(run(&k2, "ctcss_tone", Some(88.5), None).is_err());
        assert!(run(&k2, "nonsense", Some(1.0), None).is_err());
        assert!(run(&k2, "split", None, None).is_err(), "a value is needed");
    }

    #[test]
    fn remembers_what_was_set() {
        let cx = ControlContext {
            freq_hz: Some(7_010_000),
            ..ControlContext::default()
        };
        let after = settings_after(&req("split_offset", Some(1000.0), None), &cx);
        assert_eq!(after[0].0, "split");
        assert_eq!(after[1].1.value, Some(7_011_000.0));
        let after = settings_after(&req("rit", Some(-200.0), None), &cx);
        assert_eq!(after.len(), 2);
        assert!(settings_after(&req("vfo", None, Some("VFOB")), &cx).is_empty());
        let after = settings_after(&req("rptr_shift", None, Some("-")), &cx);
        assert_eq!(after[0].1.text.as_deref(), Some("-"));
        assert!(!after[0].1.read);
    }

    #[test]
    fn reads_answers() {
        let lines = |s: &str| s.lines().map(str::to_owned).collect::<Vec<_>>();
        let r = parse_reply(&lines("get_split_vfo:\nSplit: 1\nTX VFO: VFOB\nRPRT 0")).unwrap();
        let got = read_setting("split", &r);
        assert_eq!(got[0].1.value, Some(1.0));
        assert_eq!(got[1].1.text.as_deref(), Some("VFOB"));
        let r = parse_reply(&lines("get_ant: 0\nAntCurr: ANT2 \nOption: 0\nRPRT 0")).unwrap();
        assert_eq!(read_setting("ant", &r)[0].1.value, Some(2.0));
        let r = parse_reply(&lines("get_rit:\nRIT: -120\nRPRT 0")).unwrap();
        assert_eq!(read_setting("rit", &r)[0].1.value, Some(-120.0));
        let r = parse_reply(&lines("get_func: NB\n1\nRPRT 0")).unwrap();
        assert!(read_setting("func.NB", &r)[0].1.read);
        let r = parse_reply(&lines("get_ctcss_tone:\nCTCSS Tone: 885\nRPRT 0")).unwrap();
        assert_eq!(read_setting("ctcss_tone", &r)[0].1.value, Some(88.5));
        let r = parse_reply(&lines("get_rptr_shift:\nRepeater Shift: None\nRPRT 0")).unwrap();
        assert_eq!(
            read_setting("rptr_shift", &r)[0].1.text.as_deref(),
            Some("none")
        );
    }

    #[test]
    fn band_defaults_are_in_their_bands() {
        for (band, lo, hi) in BANDS {
            let (hz, _) = band_default(band).unwrap();
            let khz = hz as f64 / 1000.0;
            assert!(khz >= *lo && khz <= *hi, "{band}");
        }
    }
}
