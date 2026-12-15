//! Rig control: the radio's settings and state, and the network-free half of talking to it.
//!
//! The Shack Server controls the radio through Hamlib's `rigctld`, which speaks to several
//! hundred radio models and lets several programs share one radio: the Shack Server and, say,
//! WS (set to Hamlib's "NET rigctl" model) are both clients of the same `rigctld`. The server
//! either starts `rigctld` itself ("managed") or uses one already running ("external").
//!
//! This module holds what needs no network: the settings, the state reported to clients,
//! reading `rigctld`'s extended responses, Hamlib's error codes, and the translation between
//! Hamlib's modes (`USB`, `PKTUSB`) and the log's (`SSB`, `FT8`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::rigcaps::{RigFeatures, RigSetting};

/// The radio, as the server has it configured.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct RigSettings {
    /// Control the radio.
    pub enabled: bool,
    /// Start `rigctld` (`managed`) or use one already running (`external`).
    pub connection: RigConnection,
    /// `rigctld`'s path, for `managed`. Empty: look for it on the PATH and in the usual
    /// install folders.
    pub rigctld_path: String,
    /// Hamlib's model number, for `managed` (1022 is the FT-857, 2021 the K2, 1 a dummy).
    pub model: u32,
    /// The radio's serial port, for `managed`: `COM3`, `/dev/ttyUSB0`.
    pub serial_port: String,
    /// The serial speed, for `managed`; 0 for the model's default.
    pub baud: u32,
    /// Further `rigctld` arguments, for `managed`, such as `--set-conf=rts_state=OFF`.
    pub extra_args: String,
    /// Where `rigctld` listens. For `managed`, other programs (WS) connect here too.
    pub host: String,
    pub port: u16,
    /// How often to read the radio, in milliseconds (250 to 5000).
    pub poll_ms: u32,
    /// The longest one transmission may last before the server releases PTT, in seconds
    /// (10 to 600).
    pub tx_timeout_s: u32,
    /// The rig mode used for data modes (FT8, RTTY by AFSK and so on) when tuning to a spot:
    /// `USB` suits every radio; `PKTUSB` selects a radio's data mode where it has one.
    pub data_mode: String,
}

impl Default for RigSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            connection: RigConnection::Managed,
            rigctld_path: String::new(),
            model: 1,
            serial_port: String::new(),
            baud: 0,
            extra_args: String::new(),
            host: "127.0.0.1".into(),
            port: 4532,
            poll_ms: 1000,
            tx_timeout_s: 180,
            data_mode: "USB".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RigConnection {
    Managed,
    External,
}

impl RigConnection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Managed => "managed",
            Self::External => "external",
        }
    }

    pub fn parse(s: &str) -> Self {
        if s == "external" {
            Self::External
        } else {
            Self::Managed
        }
    }
}

impl RigSettings {
    /// Checks the settings, putting values in range and tidying text. Errors name what is
    /// wrong in words.
    pub fn validated(mut self) -> Result<Self, String> {
        self.rigctld_path = self.rigctld_path.trim().to_owned();
        self.serial_port = self.serial_port.trim().to_owned();
        self.extra_args = self.extra_args.trim().to_owned();
        self.host = self.host.trim().to_owned();
        self.data_mode = self.data_mode.trim().to_ascii_uppercase();
        if self.host.is_empty() {
            self.host = "127.0.0.1".into();
        }
        if self.port == 0 {
            return Err("the rigctld port must be between 1 and 65535".into());
        }
        if self.enabled && self.connection == RigConnection::Managed {
            if self.model == 0 {
                return Err("choose the radio's model".into());
            }
            // Hamlib's dummy (1) and network models (2 and up to 9) need no serial port.
            if self.model >= 10 && self.serial_port.is_empty() {
                return Err("give the radio's serial port, such as COM3".into());
            }
        }
        if !matches!(self.data_mode.as_str(), "USB" | "PKTUSB") {
            return Err("the data mode must be USB or PKTUSB".into());
        }
        self.poll_ms = self.poll_ms.clamp(250, 5000);
        self.tx_timeout_s = self.tx_timeout_s.clamp(10, 600);
        Ok(self)
    }
}

/// What the radio is doing, as last read.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct RigState {
    /// How the link to the radio stands.
    pub link: RigLink,
    /// What went wrong, when it isn't working.
    pub message: Option<String>,
    /// The radio's model, as Hamlib names it.
    pub model_name: Option<String>,
    pub freq_hz: Option<u64>,
    /// The band of the frequency, such as `20m`.
    pub band: Option<String>,
    /// Hamlib's name for the mode: `USB`, `CW`, `PKTUSB`…
    pub rig_mode: Option<String>,
    /// The receive bandwidth in hertz.
    pub passband_hz: Option<u32>,
    pub vfo: Option<String>,
    /// Transmitting.
    pub ptt: bool,
    /// Signal strength in dB relative to S9 (Hamlib's `STRENGTH`), when receiving.
    pub strength_db: Option<i32>,
    /// Output power as a fraction of full power (0 to 1), when transmitting.
    pub power: Option<f32>,
    /// Output power in watts, when transmitting, for radios that report watts rather than a
    /// share of full power (the FT-857, for one).
    pub power_w: Option<f32>,
    /// Standing-wave ratio, when transmitting.
    pub swr: Option<f32>,
    /// The ALC meter (0 to 1), when transmitting, for radios that report it.
    pub alc: Option<f32>,
    /// The longest one transmission may last, in seconds.
    pub tx_timeout_s: u32,
    /// When the server last read the radio, ISO 8601 UTC.
    pub updated: Option<String>,
    /// Hamlib's version, as `rigctld` reports it.
    pub hamlib_version: Option<String>,
    /// The controls this radio has, from Hamlib's description of it; `None` until connected,
    /// or when `rigctld` can't describe the radio.
    pub features: Option<RigFeatures>,
    /// The controls' values as last known, by control id (`split`, `rit`, `func.NB`,
    /// `level.PREAMP`…; see `ControlRequest`).
    pub controls: BTreeMap<String, RigSetting>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RigLink {
    /// Rig control is switched off.
    #[default]
    Off,
    /// Starting `rigctld` or connecting to it.
    Connecting,
    /// Reading the radio.
    Connected,
    /// `rigctld` is running but the radio doesn't answer.
    NoRadio,
    /// Couldn't start or reach `rigctld`; trying again shortly.
    Retrying,
}

/// A model `rigctld` can drive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct RigModel {
    pub number: u32,
    pub maker: String,
    pub model: String,
    /// Hamlib's own view of its support: `Stable`, `Beta`, `Alpha`, `Untested`.
    pub status: String,
}

/// Reads `rigctld -l`: one model per line after the heading, in columns.
pub fn parse_model_list(text: &str) -> Vec<RigModel> {
    let mut header: Option<(usize, usize, usize, usize)> = None;
    let mut out = Vec::new();
    for line in text.lines() {
        if let (Some(mfg), Some(model), Some(version), Some(status)) = (
            line.find("Mfg"),
            line.find("Model"),
            line.find("Version"),
            line.find("Status"),
        ) && line.trim_start().starts_with("Rig #")
        {
            header = Some((mfg, model, version, status));
            continue;
        }
        let Some((mfg, model, version, status)) = header else {
            continue;
        };
        let cell = |from: usize, to: usize| line.get(from..to.min(line.len())).unwrap_or("").trim();
        let Ok(number) = line.get(..mfg).unwrap_or("").trim().parse::<u32>() else {
            continue;
        };
        let status_end = line[status.min(line.len())..]
            .find("  ")
            .map_or(line.len(), |i| status + i);
        out.push(RigModel {
            number,
            maker: cell(mfg, model).to_owned(),
            model: cell(model, version).to_owned(),
            status: cell(status, status_end).to_owned(),
        });
    }
    out
}

/// One answer from `rigctld` in its extended form (commands sent with a leading `+`): an
/// echo of the command, then `Key: value` lines (or bare values), then `RPRT n`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    /// The `Key: value` lines, in order. A bare value has an empty key.
    pub fields: Vec<(String, String)>,
    /// Hamlib's result: 0 for success, otherwise a negative error code.
    pub code: i32,
}

impl Reply {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
    }

    /// The first bare value (as `get_level` gives), else the first value.
    pub fn value(&self) -> Option<&str> {
        self.fields
            .iter()
            .find(|(k, _)| k.is_empty())
            .or_else(|| self.fields.first())
            .map(|(_, v)| v.as_str())
    }

    pub fn ok(&self) -> bool {
        self.code == 0
    }
}

/// Reads the lines of one extended answer, the `RPRT` line included. The first line, the
/// echoed command, is skipped.
pub fn parse_reply(lines: &[String]) -> Result<Reply, String> {
    let last = lines.last().ok_or("an empty answer")?;
    let code = last
        .trim()
        .strip_prefix("RPRT")
        .and_then(|n| n.trim().parse::<i32>().ok())
        .ok_or_else(|| format!("an answer not ending in RPRT: {last:?}"))?;
    let body = if lines.len() >= 2 {
        &lines[1..lines.len() - 1]
    } else {
        &[][..]
    };
    let fields = body
        .iter()
        .map(|l| match l.split_once(": ") {
            Some((k, v)) => (k.trim().to_owned(), v.trim().to_owned()),
            None => (String::new(), l.trim().to_owned()),
        })
        .collect();
    Ok(Reply { fields, code })
}

/// Hamlib's error codes, in words.
pub fn error_text(code: i32) -> &'static str {
    match -code {
        0 => "no error",
        1 => "invalid parameter",
        2 => "invalid configuration (serial port, speed?)",
        3 => "out of memory",
        4 => "not implemented for this radio",
        5 => "the radio didn't answer in time (is it on, and the port and speed right?)",
        6 => "input/output error (is the cable connected?)",
        7 => "internal Hamlib error",
        8 => "protocol error",
        9 => "command rejected by the radio",
        10 => "answer truncated",
        11 => "not available on this radio",
        12 => "VFO not targetable",
        13 => "bus error",
        14 => "bus busy (another program using the port?)",
        15 => "invalid argument",
        16 => "invalid VFO",
        17 => "argument out of range",
        _ => "unknown Hamlib error",
    }
}

/// Codes meaning a feature the radio (or its Hamlib driver) doesn't have, rather than a fault.
pub fn is_unsupported(code: i32) -> bool {
    matches!(-code, 4 | 11)
}

/// Codes meaning the radio itself isn't answering.
pub fn is_no_radio(code: i32) -> bool {
    matches!(-code, 5 | 6 | 13)
}

/// What a rig mode means for the log: the mode and submode to log, or `None` for a data mode,
/// whose log mode (FT8, RTTY…) the radio can't tell.
pub fn log_mode_for(rig_mode: &str) -> Option<(&'static str, Option<&'static str>)> {
    Some(match rig_mode.trim().to_ascii_uppercase().as_str() {
        "USB" => ("SSB", Some("USB")),
        "LSB" => ("SSB", Some("LSB")),
        "CW" | "CWR" => ("CW", None),
        "AM" | "SAM" | "AMS" => ("AM", None),
        "FM" | "FMN" | "WFM" => ("FM", None),
        _ => return None,
    })
}

/// The rig mode to set for a log mode on a frequency: SSB is LSB below 10 MHz (except 60 m,
/// which is USB) and USB above; CW, AM and FM are themselves; RTTY and every other digital
/// mode is `data_mode` (`USB` or `PKTUSB`). `None` for a mode with no single answer.
pub fn rig_mode_for(log_mode: &str, freq_hz: u64, data_mode: &str) -> Option<String> {
    let mode = log_mode.trim().to_ascii_uppercase();
    Some(match mode.as_str() {
        "" => return None,
        "SSB" | "PHONE" => {
            let sixty = (5_250_000..=5_450_000).contains(&freq_hz);
            if freq_hz < 10_000_000 && !sixty {
                "LSB"
            } else {
                "USB"
            }
            .to_owned()
        }
        "USB" | "LSB" | "CW" | "AM" | "FM" => mode,
        "CWR" => "CW".to_owned(),
        _ => data_mode.to_owned(),
    })
}

/// Hertz as a radio shows them: `14.074.00` (MHz, kHz, tens of hertz).
pub fn format_freq(hz: u64) -> String {
    let mhz = hz / 1_000_000;
    let khz = hz / 1000 % 1000;
    let tens = hz % 1000 / 10;
    format!("{mhz}.{khz:03}.{tens:02}")
}

/// A frequency typed by an operator: `14.074` (MHz, with a point), `14074` or `14074.5` (kHz),
/// `14.074.00` (as a radio shows it). `None` if it can't be read or is out of 30 kHz to 10 GHz.
pub fn parse_freq(text: &str) -> Option<u64> {
    let t = text.trim().to_ascii_lowercase().replace([' ', ','], "");
    let (number, unit) = if let Some(n) = t.strip_suffix("mhz") {
        (n.to_owned(), 1e6)
    } else if let Some(n) = t.strip_suffix("khz") {
        (n.to_owned(), 1e3)
    } else if let Some(n) = t.strip_suffix("hz") {
        (n.to_owned(), 1.0)
    } else {
        let dots = t.matches('.').count();
        if dots == 2 {
            // 14.074.00: the radio's own form.
            let mut parts = t.splitn(2, '.');
            let mhz = parts.next()?;
            let rest = parts.next()?.replacen('.', "", 1);
            (format!("{mhz}.{rest}"), 1e6)
        } else {
            let value: f64 = t.parse().ok()?;
            // Under 1000 with a point: MHz. Otherwise kHz, as on cluster spots.
            (t.clone(), if value < 1000.0 { 1e6 } else { 1e3 })
        }
    };
    let value: f64 = number.parse().ok()?;
    let hz = (value * unit).round();
    (30_000.0..=10e9).contains(&hz).then_some(hz as u64)
}

/// A signal strength in dB relative to S9 as S units: `S7`, `S9`, `S9+20`.
pub fn s_units(db: i32) -> String {
    if db > 0 {
        format!("S9+{db}")
    } else {
        // 6 dB to the S unit.
        let s = (9 + db.div_euclid(6) + i32::from(db.rem_euclid(6) >= 3)).clamp(0, 9);
        format!("S{s}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(s: &str) -> Vec<String> {
        s.lines().map(str::to_owned).collect()
    }

    #[test]
    fn reads_extended_answers() {
        let r = parse_reply(&lines("get_mode:\nMode: USB\nPassband: 2400\nRPRT 0")).unwrap();
        assert!(r.ok());
        assert_eq!(
            (r.get("mode"), r.get("Passband")),
            (Some("USB"), Some("2400"))
        );
        let r = parse_reply(&lines("get_level: STRENGTH\n-32\nRPRT 0")).unwrap();
        assert_eq!(r.value(), Some("-32"));
        let r = parse_reply(&lines("get_ptt:\nRPRT -11")).unwrap();
        assert_eq!(r.code, -11);
        assert!(is_unsupported(r.code));
        assert!(parse_reply(&lines("get_freq:\nFrequency: 1")).is_err());
    }

    #[test]
    fn reads_the_model_list() {
        let text = " Rig #  Mfg                    Model                   Version         Status      Macro
     1  Hamlib                 Dummy                   20221128.0      Stable      RIG_MODEL_DUMMY
  1022  Yaesu                  FT-857                  20230206.0      Stable      RIG_MODEL_FT857
  2021  Elecraft               K2                      20230318.0      Stable      RIG_MODEL_K2
initrigs4_dummy: _init called";
        let models = parse_model_list(text);
        assert_eq!(models.len(), 3);
        assert_eq!(
            models[1],
            RigModel {
                number: 1022,
                maker: "Yaesu".into(),
                model: "FT-857".into(),
                status: "Stable".into()
            }
        );
        assert_eq!(models[2].model, "K2");
    }

    #[test]
    fn maps_modes_both_ways() {
        assert_eq!(log_mode_for("usb"), Some(("SSB", Some("USB"))));
        assert_eq!(log_mode_for("CWR"), Some(("CW", None)));
        assert_eq!(log_mode_for("PKTUSB"), None);
        assert_eq!(
            rig_mode_for("SSB", 7_150_000, "USB").as_deref(),
            Some("LSB")
        );
        assert_eq!(
            rig_mode_for("SSB", 5_357_000, "USB").as_deref(),
            Some("USB"),
            "60 m is USB"
        );
        assert_eq!(
            rig_mode_for("SSB", 14_200_000, "USB").as_deref(),
            Some("USB")
        );
        assert_eq!(rig_mode_for("CW", 7_010_000, "USB").as_deref(), Some("CW"));
        assert_eq!(
            rig_mode_for("FT8", 14_074_000, "PKTUSB").as_deref(),
            Some("PKTUSB")
        );
        assert_eq!(
            rig_mode_for("RTTY", 14_080_000, "USB").as_deref(),
            Some("USB")
        );
        assert_eq!(rig_mode_for("", 14_080_000, "USB"), None);
    }

    #[test]
    fn frequencies_read_and_shown_as_on_a_radio() {
        assert_eq!(format_freq(14_074_000), "14.074.00");
        assert_eq!(format_freq(7_001_230), "7.001.23");
        assert_eq!(format_freq(144_300_000), "144.300.00");
        assert_eq!(parse_freq("14.074"), Some(14_074_000));
        assert_eq!(parse_freq("14074"), Some(14_074_000));
        assert_eq!(parse_freq("14074.5"), Some(14_074_500));
        assert_eq!(parse_freq("14.074.50"), Some(14_074_500));
        assert_eq!(parse_freq("7 074 kHz"), Some(7_074_000));
        assert_eq!(parse_freq("145.8 MHz"), Some(145_800_000));
        assert_eq!(parse_freq("1296.2 MHz"), Some(1_296_200_000));
        assert_eq!(parse_freq("1,840"), Some(1_840_000), "1000 and over is kHz");
        assert_eq!(parse_freq("nonsense"), None);
        assert_eq!(parse_freq("5"), Some(5_000_000));
        assert_eq!(parse_freq("0.01"), None);
    }

    #[test]
    fn s_meter() {
        assert_eq!(s_units(0), "S9");
        assert_eq!(s_units(-6), "S8");
        assert_eq!(s_units(-32), "S4");
        assert_eq!(s_units(-60), "S0");
        assert_eq!(s_units(20), "S9+20");
    }

    #[test]
    fn settings_are_checked() {
        let on = RigSettings {
            enabled: true,
            model: 1022,
            ..RigSettings::default()
        };
        assert!(on.clone().validated().unwrap_err().contains("serial port"));
        let ok = RigSettings {
            serial_port: " COM3 ".into(),
            poll_ms: 10,
            ..on
        }
        .validated()
        .unwrap();
        assert_eq!((ok.serial_port.as_str(), ok.poll_ms), ("COM3", 250));
        assert!(
            RigSettings {
                data_mode: "LSB".into(),
                ..RigSettings::default()
            }
            .validated()
            .is_err()
        );
    }
}
