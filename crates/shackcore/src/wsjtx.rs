//! The WSJT-X UDP network protocol (also spoken by JTDX and similar programs).
//!
//! Each datagram is a Qt `QDataStream`: big-endian integers, strings as a 32-bit length then
//! UTF-8 bytes (length `0xFFFFFFFF` means null), booleans as one byte. The layout follows
//! `NetworkMessage.hpp` in the WSJT-X source. Only the messages a logbook needs are decoded;
//! the rest come back as [`Message::Other`].

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::geo::Position;
use crate::spot::{SpotStatus, band_for_khz};

const MAGIC: u32 = 0xADBC_CBDA;

/// WSJT-X is announcing itself (every 15 seconds or so).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Heartbeat {
    /// The instance name, normally `WSJT-X` (or the rig name when several run).
    pub id: String,
    pub version: String,
    pub revision: String,
}

/// What WSJT-X is doing right now.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct WsjtxStatus {
    pub id: String,
    /// Dial frequency in hertz.
    pub dial_freq_hz: u64,
    pub mode: String,
    /// The station being worked, as typed or selected in WSJT-X.
    pub dx_call: String,
    pub report: String,
    pub tx_mode: String,
    pub tx_enabled: bool,
    pub transmitting: bool,
    pub decoding: bool,
    pub rx_df: u32,
    pub tx_df: u32,
    pub de_call: String,
    pub de_grid: String,
    pub dx_grid: String,
    pub sub_mode: String,
    /// The message WSJT-X is sending or about to send.
    pub tx_message: String,
    /// WSJT-X's configuration (rig profile) name.
    pub config_name: String,
}

/// One decoded message.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Decode {
    pub id: String,
    /// False when this repeats an earlier decode (a re-decode after a window finished).
    pub new: bool,
    /// UTC time of the decode, `HH:MM:SS`.
    pub time: String,
    /// The same time exactly as WSJT-X sent it (milliseconds since midnight UTC). A reply has
    /// to give it back unchanged for WSJT-X to find the decode, and FT4 decodes fall on half
    /// seconds, so `time` alone isn't enough. Internal: not part of the API.
    #[serde(skip)]
    pub time_ms: u32,
    pub snr: i32,
    /// Time offset of the signal, seconds.
    pub dt: f64,
    /// Audio frequency of the signal, hertz.
    pub df: u32,
    /// WSJT-X's one-character mode code (`~` for FT8, `+` for FT4).
    pub mode: String,
    pub message: String,
    pub low_confidence: bool,
    pub off_air: bool,
    /// The calling station, when the message is a CQ.
    pub cq_call: Option<String>,
    /// How the calling station stands against the log. Filled in by the server for CQs.
    pub status: Option<SpotStatus>,
    /// The calling station's DXCC entity, when DXCC data is loaded.
    pub country: Option<String>,
    /// The station that sent the message, when it is one of the standard forms (a CQ, a
    /// reply, a report or a sign-off). Unlike `status` this is filled in for every part of an
    /// exchange, not only CQs, so every station heard can be shown on a map.
    pub heard: Option<Heard>,
    /// The message is addressed to this station (`ZL2CH K1ABC FN42`, `ZL2CH K1ABC -12`), by
    /// someone else: a station calling or answering us. Filled in by the server.
    #[serde(default)]
    pub to_me: bool,
}

/// The station that sent a decoded message, and what is known about it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Heard {
    pub call: String,
    /// The station's locator: from this message, or remembered from an earlier message of
    /// the same station (a CQ or a reply carries it; reports and sign-offs don't).
    pub grid: Option<String>,
    /// Where the station is, from the locator or else its DXCC entity. Filled in by the server.
    pub position: Option<Position>,
    /// How the station stands against the log. Filled in by the server.
    pub status: Option<SpotStatus>,
    /// What the station would add for each award. Filled in by the server.
    #[serde(default)]
    pub needs: Vec<crate::awards::Need>,
    /// The station summed up for colouring and sorting. Filled in by the server.
    pub tier: Option<crate::awards::Tier>,
    /// When the station is on the watch list: the entry's note, or its pattern.
    #[serde(default)]
    pub watch: Option<String>,
    /// The station's DXCC entity, when DXCC data is loaded. Filled in by the server.
    pub country: Option<String>,
}

/// A QSO WSJT-X has logged.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct QsoLogged {
    pub id: String,
    pub date_off: String,
    pub time_off: String,
    pub dx_call: String,
    pub dx_grid: String,
    pub tx_freq_hz: u64,
    pub mode: String,
    pub report_sent: String,
    pub report_received: String,
    pub tx_power: String,
    pub comments: String,
    pub name: String,
    pub date_on: String,
    pub time_on: String,
    pub operator_call: String,
    pub my_call: String,
    pub my_grid: String,
}

/// A decoded datagram.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    Heartbeat(Heartbeat),
    Status(WsjtxStatus),
    Decode(Decode),
    /// The decode window was cleared.
    Clear {
        id: String,
    },
    QsoLogged(QsoLogged),
    /// WSJT-X is shutting down.
    Close {
        id: String,
    },
    /// The logged QSO as an ADIF record, sent after [`Message::QsoLogged`].
    LoggedAdif {
        id: String,
        adif: String,
    },
    /// Any other message type.
    Other(u32),
}

impl Message {
    /// The sending instance's id (normally `WSJT-X`), if the message type is one this module reads.
    pub fn id(&self) -> Option<&str> {
        match self {
            Self::Heartbeat(h) => Some(&h.id),
            Self::Status(s) => Some(&s.id),
            Self::Decode(d) => Some(&d.id),
            Self::QsoLogged(q) => Some(&q.id),
            Self::Clear { id } | Self::Close { id } | Self::LoggedAdif { id, .. } => Some(id),
            Self::Other(_) => None,
        }
    }
}

struct Reader<'a> {
    data: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.data.len() < n {
            return Err("datagram ends early".into());
        }
        let (head, rest) = self.data.split_at(n);
        self.data = rest;
        Ok(head)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_be_bytes(
            self.take(4)?.try_into().unwrap_or_default(),
        ))
    }
    fn i32(&mut self) -> Result<i32, String> {
        Ok(self.u32()? as i32)
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_be_bytes(
            self.take(8)?.try_into().unwrap_or_default(),
        ))
    }
    fn f64(&mut self) -> Result<f64, String> {
        Ok(f64::from_bits(self.u64()?))
    }
    fn bool(&mut self) -> Result<bool, String> {
        Ok(self.u8()? != 0)
    }
    fn string(&mut self) -> Result<String, String> {
        let len = self.u32()?;
        if len == u32::MAX {
            return Ok(String::new());
        }
        let bytes = self.take(len as usize)?;
        Ok(String::from_utf8_lossy(bytes).into_owned())
    }
    /// A `QDateTime` (Qt 5 layout): Julian day, time of day, then the time spec.
    fn date_time(&mut self) -> Result<(String, String), String> {
        let julian = self.u64()? as i64;
        let ms = self.u32()?;
        match self.u8()? {
            2 => {
                self.i32()?; // offset from UTC, in seconds
            }
            3 => {
                self.string()?; // time zone id
            }
            _ => {}
        }
        Ok((civil_date(julian), clock(ms)))
    }
}

fn clock(ms: u32) -> String {
    let s = ms / 1000;
    format!("{:02}:{:02}:{:02}", (s / 3600) % 24, (s / 60) % 60, s % 60)
}

/// `YYYY-MM-DD` for a Julian day number (2440588 is 1970-01-01).
fn civil_date(julian: i64) -> String {
    let z = julian - 2_440_588 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Decodes one datagram.
pub fn parse(datagram: &[u8]) -> Result<Message, String> {
    let mut r = Reader { data: datagram };
    if r.u32()? != MAGIC {
        return Err("not a WSJT-X datagram".into());
    }
    let _schema = r.u32()?;
    let kind = r.u32()?;
    let id = r.string()?;
    Ok(match kind {
        0 => {
            r.u32()?; // highest schema the sender supports
            Message::Heartbeat(Heartbeat {
                id,
                version: r.string().unwrap_or_default(),
                revision: r.string().unwrap_or_default(),
            })
        }
        1 => {
            let mut s = WsjtxStatus {
                id,
                dial_freq_hz: r.u64()?,
                mode: r.string()?,
                dx_call: r.string()?,
                report: r.string()?,
                tx_mode: r.string()?,
                tx_enabled: r.bool()?,
                transmitting: r.bool()?,
                decoding: r.bool()?,
                rx_df: r.u32()?,
                tx_df: r.u32()?,
                ..WsjtxStatus::default()
            };
            // Later fields are missing from older versions: keep what is there.
            let _ = (|| -> Result<(), String> {
                s.de_call = r.string()?;
                s.de_grid = r.string()?;
                s.dx_grid = r.string()?;
                r.bool()?; // Tx watchdog
                s.sub_mode = r.string()?;
                r.bool()?; // fast mode
                r.u8()?; // special operation mode
                r.u32()?; // frequency tolerance
                r.u32()?; // T/R period
                s.config_name = r.string()?;
                s.tx_message = r.string()?;
                Ok(())
            })();
            Message::Status(s)
        }
        2 => {
            let new = r.bool()?;
            let time_ms = r.u32()?;
            let mut d = Decode {
                id,
                new,
                time: clock(time_ms),
                time_ms,
                snr: r.i32()?,
                dt: r.f64()?,
                df: r.u32()?,
                mode: r.string()?,
                message: r.string()?,
                ..Decode::default()
            };
            d.low_confidence = r.bool().unwrap_or(false);
            d.off_air = r.bool().unwrap_or(false);
            d.cq_call = cq_call(&d.message);
            d.heard = sender(&d.message).map(|(call, grid)| Heard {
                call,
                grid,
                ..Heard::default()
            });
            Message::Decode(d)
        }
        3 => Message::Clear { id },
        5 => {
            let (date_off, time_off) = r.date_time()?;
            let dx_call = r.string()?;
            let dx_grid = r.string()?;
            let tx_freq_hz = r.u64()?;
            let mode = r.string()?;
            let report_sent = r.string()?;
            let report_received = r.string()?;
            let tx_power = r.string()?;
            let comments = r.string()?;
            let name = r.string()?;
            let (date_on, time_on) = r.date_time()?;
            let mut q = QsoLogged {
                id,
                date_off,
                time_off,
                dx_call,
                dx_grid,
                tx_freq_hz,
                mode,
                report_sent,
                report_received,
                tx_power,
                comments,
                name,
                date_on,
                time_on,
                ..QsoLogged::default()
            };
            q.operator_call = r.string().unwrap_or_default();
            q.my_call = r.string().unwrap_or_default();
            q.my_grid = r.string().unwrap_or_default();
            Message::QsoLogged(q)
        }
        6 => Message::Close { id },
        12 => Message::LoggedAdif {
            id,
            adif: r.string()?,
        },
        other => Message::Other(other),
    })
}

/// Builds a Reply datagram: asks WSJT-X to act on one of its decodes exactly as if the
/// operator had double-clicked it in the Band Activity window.
///
/// WSJT-X only acts if "Accept UDP requests" is ticked in its Reporting settings and the
/// decode is still in its Band Activity window; it matches the decode on every field, so they
/// are sent back exactly as received. It starts calling by itself only for a CQ or QRZ (or
/// with Hold Tx Freq ticked); for other messages it sets up the reply as a double-click does.
/// The datagram must go to the address WSJT-X sends its own messages from.
pub fn reply(decode: &Decode) -> Vec<u8> {
    let mut out = Vec::with_capacity(64 + decode.message.len());
    let string = |out: &mut Vec<u8>, s: &str| {
        out.extend((s.len() as u32).to_be_bytes());
        out.extend(s.as_bytes());
    };
    out.extend(MAGIC.to_be_bytes());
    out.extend(2u32.to_be_bytes()); // schema 2 (Qt 5.2 stream layout), understood by all versions
    out.extend(4u32.to_be_bytes()); // Reply
    string(&mut out, &decode.id);
    out.extend(decode.time_ms.to_be_bytes());
    out.extend(decode.snr.to_be_bytes());
    out.extend(decode.dt.to_bits().to_be_bytes()); // float, serialised as a double
    out.extend(decode.df.to_be_bytes());
    string(&mut out, &decode.mode);
    string(&mut out, &decode.message);
    out.push(u8::from(decode.low_confidence));
    out.push(0); // no keyboard modifiers: a plain double-click
    out
}

/// Builds a Halt Tx datagram. With `auto_only` false it is WSJT-X's *Halt Tx* button: the
/// transmission stops at once and *Enable Tx* is turned off. With `auto_only` true only
/// *Enable Tx* is turned off, so the current transmission finishes and no more follow.
pub fn halt_tx(id: &str, auto_only: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(32 + id.len());
    out.extend(MAGIC.to_be_bytes());
    out.extend(2u32.to_be_bytes());
    out.extend(8u32.to_be_bytes()); // Halt Tx
    out.extend((id.len() as u32).to_be_bytes());
    out.extend(id.as_bytes());
    out.push(u8::from(auto_only));
    out
}

/// A datagram to WSJT-X being built, field by field, as Qt's `QDataStream` lays them out.
struct Out(Vec<u8>);

impl Out {
    fn new(kind: u32, id: &str) -> Self {
        let mut out = Self(Vec::with_capacity(64));
        out.u32(MAGIC).u32(2).u32(kind).s(id);
        out
    }
    fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend(v.to_be_bytes());
        self
    }
    fn u16(&mut self, v: u16) -> &mut Self {
        self.0.extend(v.to_be_bytes());
        self
    }
    fn u8(&mut self, v: u8) -> &mut Self {
        self.0.push(v);
        self
    }
    fn bool(&mut self, v: bool) -> &mut Self {
        self.u8(u8::from(v))
    }
    fn s(&mut self, v: &str) -> &mut Self {
        self.u32(v.len() as u32);
        self.0.extend(v.as_bytes());
        self
    }
    /// A `QColor`: its kind (1 for RGB, 0 for none), then alpha, red, green and blue as 16-bit
    /// values, and padding. An invalid colour cancels a highlight.
    fn colour(&mut self, rgb: Option<Rgb>) -> &mut Self {
        match rgb {
            Some(Rgb(r, g, b)) => self
                .u8(1)
                .u16(0xffff)
                .u16(u16::from(r) * 257)
                .u16(u16::from(g) * 257)
                .u16(u16::from(b) * 257)
                .u16(0),
            None => self.u8(0).u16(0xffff).u16(0).u16(0).u16(0).u16(0),
        }
    }
    fn done(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.0)
    }
}

/// A colour for WSJT-X's Band Activity window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

/// Builds a Location datagram: the locator WSJT-X uses until it is restarted, instead of the
/// one in its settings, for operating portable or mobile. Four or six characters.
pub fn location(id: &str, grid: &str) -> Vec<u8> {
    Out::new(11, id).s(grid).done()
}

/// Builds a Highlight Callsign datagram: colours the callsign in WSJT-X's Band Activity
/// window (background, then text), or with `None` takes the colours off again.
pub fn highlight(id: &str, call: &str, colours: Option<(Rgb, Rgb)>) -> Vec<u8> {
    let mut out = Out::new(13, id);
    out.s(call);
    match colours {
        Some((bg, fg)) => out.colour(Some(bg)).colour(Some(fg)),
        None => out.colour(None).colour(None),
    };
    out.bool(false).done() // every period, not only the last
}

/// What a Configure datagram changes; empty text leaves that setting as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct WsjtxConfigureRequest {
    /// The mode, as WSJT-X names it: `FT8`, `FT4`, `JT65`…
    #[serde(default)]
    pub mode: String,
    /// The station to work: WSJT-X's *DX Call*.
    #[serde(default)]
    pub dx_call: String,
    /// Its locator: WSJT-X's *DX Grid*.
    #[serde(default)]
    pub dx_grid: String,
    /// Where to listen in the passband, in hertz (WSJT-X's *Rx* frequency): the audio
    /// offset of the station's signal. None leaves it as it is.
    #[serde(default)]
    pub rx_df: Option<u32>,
    /// Make up the messages for the DX call, as WSJT-X's *Generate Std Msgs* does.
    #[serde(default = "yes")]
    pub generate_messages: bool,
}

fn yes() -> bool {
    true
}

/// Builds a Configure datagram (WSJT-X 2.x): sets the mode, DX call and grid, and makes up the
/// messages. Frequency tolerance, T/R period and Rx DF are left as they are; fast mode is off
/// (it only applies to the JT9 and MSK144 fast modes).
pub fn configure(id: &str, c: &WsjtxConfigureRequest) -> Vec<u8> {
    Out::new(15, id)
        .s(&c.mode)
        .u32(u32::MAX) // frequency tolerance: no change
        .s("") // submode: no change
        .bool(false) // fast mode
        .u32(u32::MAX) // T/R period: no change
        .u32(c.rx_df.filter(|&f| f <= 5000).unwrap_or(u32::MAX)) // Rx DF, or no change
        .s(&c.dx_call)
        .s(&c.dx_grid)
        .bool(c.generate_messages)
        .done()
}

/// The kinds of station that can be highlighted in WSJT-X's Band Activity window.
pub const HIGHLIGHT_KINDS: &[&str] = &["dxcc", "dxcc_unconfirmed", "slot", "award", "watch"];

/// The highlight for a heard station, if it is one of the kinds chosen: a key for what it is,
/// and the background and text colours. A new country outranks the watch list; the watch list
/// outranks the other needs.
pub fn highlight_for(
    tier: Option<crate::awards::Tier>,
    watched: bool,
    chosen: &[String],
) -> Option<(&'static str, Rgb, Rgb)> {
    use crate::awards::Tier;
    let on = |k: &str| chosen.iter().any(|c| c == k);
    let white = Rgb(255, 255, 255);
    let black = Rgb(0, 0, 0);
    let tier_colour = match tier? {
        Tier::Dxcc => Some(("dxcc", Rgb(200, 30, 45), white)),
        Tier::DxccUnconfirmed => Some(("dxcc_unconfirmed", Rgb(230, 110, 0), white)),
        Tier::Slot => Some(("slot", Rgb(255, 214, 0), black)),
        Tier::Award => Some(("award", Rgb(110, 180, 255), black)),
        _ => None,
    }
    .filter(|(k, ..)| on(k));
    let watch = (watched && on("watch")).then_some(("watch", Rgb(150, 70, 220), white));
    match tier_colour {
        Some(t) if t.0 == "dxcc" => Some(t),
        t => watch.or(t),
    }
}

/// Whether WSJT-X answers a message by itself when asked to reply to it: a CQ or QRZ.
pub fn invites_reply(message: &str) -> bool {
    let m = message.trim_start().to_ascii_uppercase();
    m.starts_with("CQ ") || m.starts_with("CQDX ") || m.starts_with("QRZ ")
}

/// The calling station in a CQ message (`CQ K1ABC FN42`, `CQ DX K1ABC FN42`, `CQ POTA K1ABC`).
pub fn cq_call(message: &str) -> Option<String> {
    let mut words = message.split_whitespace();
    if !words.next()?.eq_ignore_ascii_case("CQ") {
        return None;
    }
    words
        .take(2)
        .find(|w| looks_like_call(w))
        .map(str::to_ascii_uppercase)
}

/// The station that sent a message, and the locator it gave if any, for the standard forms:
///
/// - `CQ [modifier] K1ABC [FN42]`: K1ABC is calling.
/// - `K1ABC W9XYZ EN37` or `K1ABC W9XYZ R EN37`: W9XYZ is answering, from EN37.
/// - `K1ABC W9XYZ -07`, `R-07`, `RRR`, `RR73`, `73`: W9XYZ is sending.
///
/// Hashed callsigns (`<W9XYZ/P>`) are read without their brackets; an unresolved hash
/// (`<...>`), free text, telemetry and the DXpedition multi-reply form (with `;`) give
/// `None`, since they don't say reliably who sent them.
pub fn sender(message: &str) -> Option<(String, Option<String>)> {
    if message.contains(';') {
        return None;
    }
    let words: Vec<&str> = message.split_whitespace().collect();
    let unbracket = |w: &str| w.trim_start_matches('<').trim_end_matches('>').to_owned();
    let first = *words.first()?;
    let (call_at, call) = if first.eq_ignore_ascii_case("CQ") {
        let at = words
            .iter()
            .enumerate()
            .skip(1)
            .take(2)
            .find(|(_, w)| looks_like_call(&unbracket(w)))?
            .0;
        (at, unbracket(words[at]))
    } else {
        // Both the station called and the sender must look like callsigns, which rules out
        // free text such as `TNX BOB 73 GL`.
        let to = unbracket(first);
        let from = unbracket(words.get(1)?);
        if !(looks_like_call(&to) && looks_like_call(&from)) {
            return None;
        }
        (1, from)
    };
    let mut rest = words[call_at + 1..].iter().copied();
    let grid = match rest.next() {
        Some(w) if w.eq_ignore_ascii_case("R") => rest.next(),
        other => other,
    }
    .filter(|w| is_grid(w))
    .map(|w| w.to_ascii_uppercase());
    Some((call.to_ascii_uppercase(), grid))
}

/// The Fox in a DXpedition multi-reply message, which [`sender`] declines: the Fox answers
/// several Hounds at once, `K1ABC RR73; W9XYZ <VP8TAA> -12`, and each part after the first is
/// addressed `HOUND <FOX> report`. Only that second place counts. The callsigns in the first
/// place are the Hounds being answered, not the station transmitting. `None` for anything
/// without a `;`.
pub fn fox_sender(message: &str) -> Option<String> {
    if !message.contains(';') {
        return None;
    }
    let unbracket = |w: &str| {
        w.trim_start_matches('<')
            .trim_end_matches('>')
            .to_ascii_uppercase()
    };
    // The first part (`K1ABC RR73`) names only a Hound.
    message.split(';').skip(1).find_map(|part| {
        let words: Vec<&str> = part.split_whitespace().collect();
        let (to, from) = (unbracket(words.first()?), unbracket(words.get(1)?));
        (looks_like_call(&to) && looks_like_call(&from)).then_some(from)
    })
}

/// The station a message is addressed to: the first callsign of the standard non-CQ forms
/// (`K1ABC W9XYZ EN37`, `K1ABC W9XYZ -07`, `<K1ABC/P> W9XYZ RR73`), without brackets and in
/// capitals. `None` for CQs, free text, unresolved hashes and the multi-reply form.
pub fn addressee(message: &str) -> Option<String> {
    if message.contains(';') {
        return None;
    }
    let mut words = message.split_whitespace();
    let unbracket = |w: &str| {
        w.trim_start_matches('<')
            .trim_end_matches('>')
            .to_ascii_uppercase()
    };
    let to = unbracket(words.next()?);
    let from = unbracket(words.next()?);
    if matches!(to.as_str(), "CQ" | "CQDX" | "QRZ" | "DE")
        || !(looks_like_call(&to) && looks_like_call(&from))
    {
        return None;
    }
    Some(to)
}

/// Whether a word could be a callsign: letters and digits (at least one of each), perhaps with
/// `/`, three characters or more, and not a locator.
fn looks_like_call(word: &str) -> bool {
    word.len() >= 3
        && !is_grid(word)
        && word.chars().any(|c| c.is_ascii_digit())
        && word.chars().any(|c| c.is_ascii_alphabetic())
        && word.chars().all(|c| c.is_ascii_alphanumeric() || c == '/')
}

/// A four-character Maidenhead grid such as `FN42`. `RR73` has that shape but in a message it
/// is always the sign-off (the square itself is in the Arctic Ocean), so it doesn't count.
fn is_grid(word: &str) -> bool {
    let b = word.as_bytes();
    b.len() == 4
        && !word.eq_ignore_ascii_case("RR73")
        && b[..2]
            .iter()
            .all(|c| (b'A'..=b'R').contains(&c.to_ascii_uppercase()))
        && b[2..].iter().all(u8::is_ascii_digit)
}

fn adif_field(out: &mut String, name: &str, value: &str) {
    let value = value.trim();
    if !value.is_empty() {
        out.push_str(&format!("<{name}:{}>{value}", value.len()));
    }
}

/// An ADIF record for a logged QSO, for when WSJT-X does not send its own. FT4 is written the
/// way ADIF wants it (`MFSK` with submode `FT4`), as WSJT-X does itself.
pub fn adif_record(q: &QsoLogged) -> String {
    let compact = |d: &str| d.replace('-', "");
    let clock = |t: &str| t.replace(':', "");
    let (mode, submode) = match q.mode.as_str() {
        "FT4" => ("MFSK", "FT4"),
        other => (other, ""),
    };
    let mhz = q.tx_freq_hz as f64 / 1e6;
    let mut out = String::new();
    adif_field(&mut out, "CALL", &q.dx_call);
    adif_field(&mut out, "QSO_DATE", &compact(&q.date_on));
    adif_field(&mut out, "TIME_ON", &clock(&q.time_on));
    adif_field(&mut out, "QSO_DATE_OFF", &compact(&q.date_off));
    adif_field(&mut out, "TIME_OFF", &clock(&q.time_off));
    if q.tx_freq_hz > 0 {
        if let Some(band) = band_for_khz(q.tx_freq_hz as f64 / 1e3) {
            adif_field(&mut out, "BAND", band);
        }
        adif_field(&mut out, "FREQ", &format!("{mhz:.6}"));
    }
    adif_field(&mut out, "MODE", mode);
    adif_field(&mut out, "SUBMODE", submode);
    adif_field(&mut out, "RST_SENT", &q.report_sent);
    adif_field(&mut out, "RST_RCVD", &q.report_received);
    adif_field(&mut out, "TX_PWR", &q.tx_power);
    adif_field(&mut out, "COMMENT", &q.comments);
    adif_field(&mut out, "NAME", &q.name);
    adif_field(&mut out, "GRIDSQUARE", &q.dx_grid);
    adif_field(&mut out, "OPERATOR", &q.operator_call);
    adif_field(&mut out, "STATION_CALLSIGN", &q.my_call);
    adif_field(&mut out, "MY_GRIDSQUARE", &q.my_grid);
    adif_field(&mut out, "APP_SHACKSUITE_SOURCE", "wsjtx");
    out.push_str("<EOR>\n");
    out
}

/// Adds the source tag to an ADIF record WSJT-X sent, so the log shows where it came from.
pub fn tag_adif_source(adif: &str) -> String {
    match adif.to_ascii_uppercase().rfind("<EOR>") {
        Some(at) => format!(
            "{}<APP_SHACKSUITE_SOURCE:5>wsjtx{}",
            &adif[..at],
            &adif[at..]
        ),
        None => adif.to_owned(),
    }
}

/// Where the server listens for WSJT-X.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct WsjtxSettings {
    /// Listen at all.
    pub enabled: bool,
    /// The local address to listen on. `127.0.0.1` accepts only WSJT-X on this computer;
    /// `0.0.0.0` accepts it from any computer on the network.
    pub bind_address: String,
    /// The UDP port, which must match WSJT-X's "UDP Server port number" (default 2237).
    pub port: u16,
    /// Which stations to colour in WSJT-X's Band Activity window: any of
    /// [`HIGHLIGHT_KINDS`]. Empty for none.
    #[serde(default = "default_highlight")]
    pub highlight: Vec<String>,
    /// Keep WSJT-X's locator the station's: when they differ, send the station's (for
    /// portable and mobile operating, where it changes).
    #[serde(default = "yes")]
    pub send_locator: bool,
}

fn default_highlight() -> Vec<String> {
    ["dxcc", "dxcc_unconfirmed", "slot", "watch"]
        .map(String::from)
        .to_vec()
}

impl Default for WsjtxSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            bind_address: "127.0.0.1".into(),
            port: 2237,
            highlight: default_highlight(),
            send_locator: true,
        }
    }
}

impl WsjtxSettings {
    /// Checks the settings and tidies them.
    pub fn validated(mut self) -> Result<Self, String> {
        self.bind_address = self.bind_address.trim().to_owned();
        if self.bind_address.parse::<std::net::IpAddr>().is_err() {
            return Err("bind_address: must be an IP address such as 127.0.0.1 or 0.0.0.0".into());
        }
        if self.port == 0 {
            return Err("port: must be between 1 and 65535".into());
        }
        let mut kinds: Vec<String> = Vec::new();
        for k in self.highlight.drain(..) {
            let k = k.trim().to_ascii_lowercase();
            if !HIGHLIGHT_KINDS.contains(&k.as_str()) {
                return Err(format!(
                    "highlight: {k:?} isn't one of {}",
                    HIGHLIGHT_KINDS.join(", ")
                ));
            }
            if !kinds.contains(&k) {
                kinds.push(k);
            }
        }
        self.highlight = kinds;
        Ok(self)
    }
}

/// What the WSJT-X listener is doing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ListenerState {
    #[default]
    Disabled,
    Listening,
    /// The port could not be opened (usually another program has it).
    Error,
}

/// The state of the link to WSJT-X.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct WsjtxLink {
    pub listener: ListenerState,
    /// The address being listened on, or the problem if it could not be opened.
    pub message: Option<String>,
    /// WSJT-X has been heard from recently and has not said it closed.
    pub connected: bool,
    /// When a datagram last arrived, ISO 8601 UTC.
    pub last_heard: Option<String>,
    pub version: Option<String>,
    /// WSJT-X's instance name.
    pub program: Option<String>,
    /// The latest status WSJT-X reported.
    pub status: Option<WsjtxStatus>,
}

/// Asks WSJT-X to call a station.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct WsjtxCallRequest {
    /// The station to call, as WSJT-X decoded it.
    pub call: String,
}

/// Asks WSJT-X to stop transmitting.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct WsjtxHaltRequest {
    /// Let the current transmission finish and send no more (turn off *Enable Tx*), rather
    /// than stopping at once (*Halt Tx*, the default).
    #[serde(default)]
    pub after_this_one: bool,
}

/// What was asked of WSJT-X.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct WsjtxCallResult {
    /// The decoded message WSJT-X was asked to act on.
    pub message: String,
    /// True when that message is a CQ or QRZ, which WSJT-X answers by itself (if Enable Tx
    /// allows). For any other message it only sets up the reply, as a double-click does.
    pub calling: bool,
    /// The program asked, as it names itself (`WSJT-X`, or WS's or JTDX's own name).
    pub program: Option<String>,
}

/// Published when WSJT-X logs a QSO and the server has recorded it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct QsoLoggedEvent {
    /// The QSO in the log (new, or the one it completed), when it could be found.
    pub id: Option<i64>,
    pub callsign: Option<String>,
    pub band: Option<String>,
    pub mode: Option<String>,
    /// True for a new QSO, false when it completed one already in the log.
    pub added: bool,
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Builds datagrams the way Qt's `QDataStream` would.
    #[derive(Default)]
    pub struct W(pub Vec<u8>);

    impl W {
        pub fn header(kind: u32, id: &str) -> Self {
            let mut w = W::default();
            w.u32(MAGIC).u32(3).u32(kind).s(id);
            w
        }
        pub fn u8(&mut self, v: u8) -> &mut Self {
            self.0.push(v);
            self
        }
        pub fn u32(&mut self, v: u32) -> &mut Self {
            self.0.extend(v.to_be_bytes());
            self
        }
        pub fn u64(&mut self, v: u64) -> &mut Self {
            self.0.extend(v.to_be_bytes());
            self
        }
        pub fn f64(&mut self, v: f64) -> &mut Self {
            self.u64(v.to_bits())
        }
        pub fn s(&mut self, v: &str) -> &mut Self {
            self.u32(v.len() as u32);
            self.0.extend(v.as_bytes());
            self
        }
        pub fn null(&mut self) -> &mut Self {
            self.u32(u32::MAX)
        }
        /// A UTC `QDateTime` for 2026-12-03 at the given time.
        pub fn dt(&mut self, ms: u32) -> &mut Self {
            self.u64(2_440_588 + 20_790).u32(ms).u8(1)
        }
    }

    #[test]
    fn halt_tx_datagram() {
        let d = halt_tx("WS", false);
        assert_eq!(
            d,
            [
                0xAD, 0xBC, 0xCB, 0xDA, 0, 0, 0, 2, 0, 0, 0, 8, 0, 0, 0, 2, b'W', b'S', 0
            ]
        );
        assert_eq!(*halt_tx("WS", true).last().unwrap(), 1);
    }

    #[test]
    fn julian_days_become_dates() {
        assert_eq!(civil_date(2_440_588), "1970-01-01");
        assert_eq!(civil_date(2_440_588 + 20_790), "2026-12-03");
        assert_eq!(civil_date(2_451_545), "2000-01-01");
        assert_eq!(civil_date(2_451_545 + 59), "2000-02-29");
    }

    #[test]
    fn heartbeat() {
        let mut w = W::header(0, "WSJT-X");
        w.u32(3).s("2.7.0").s("abc123");
        let Message::Heartbeat(h) = parse(&w.0).unwrap() else {
            panic!()
        };
        assert_eq!((h.id.as_str(), h.version.as_str()), ("WSJT-X", "2.7.0"));
    }

    #[test]
    fn status_including_a_short_older_layout() {
        let mut w = W::header(1, "WSJT-X");
        w.u64(14_074_000).s("FT8").s("K1ABC").s("-10").s("FT8");
        w.u8(1).u8(0).u8(1).u32(1500).u32(1500);
        let Message::Status(s) = parse(&w.0).unwrap() else {
            panic!()
        };
        assert_eq!(s.dial_freq_hz, 14_074_000);
        assert_eq!((s.mode.as_str(), s.dx_call.as_str()), ("FT8", "K1ABC"));
        assert!(s.tx_enabled && !s.transmitting && s.decoding);
        assert_eq!(s.de_call, "");

        w.s("ZL1OSC")
            .s("RF72")
            .s("FN42")
            .u8(0)
            .s("")
            .u8(0)
            .u8(0)
            .u32(20)
            .u32(15);
        w.s("Default").s("K1ABC ZL1OSC RF72");
        let Message::Status(s) = parse(&w.0).unwrap() else {
            panic!()
        };
        assert_eq!((s.de_call.as_str(), s.de_grid.as_str()), ("ZL1OSC", "RF72"));
        assert_eq!(s.tx_message, "K1ABC ZL1OSC RF72");
        assert_eq!(s.config_name, "Default");
    }

    #[test]
    fn decode() {
        let mut w = W::header(2, "WSJT-X");
        w.u8(1)
            .u32(12 * 3_600_000 + 34 * 60_000 + 15_000)
            .u32((-12i32) as u32);
        w.f64(0.3)
            .u32(1234)
            .s("~")
            .s("CQ DX K1ABC FN42")
            .u8(0)
            .u8(0);
        let Message::Decode(d) = parse(&w.0).unwrap() else {
            panic!()
        };
        assert_eq!(d.time, "12:34:15");
        assert_eq!((d.snr, d.df), (-12, 1234));
        assert!((d.dt - 0.3).abs() < 1e-9);
        assert_eq!(d.cq_call.as_deref(), Some("K1ABC"));
    }

    #[test]
    fn logged_qso_and_adif() {
        let mut w = W::header(5, "WSJT-X");
        w.dt(12 * 3_600_000 + 36 * 60_000 + 45_000);
        w.s("K1ABC")
            .s("FN42")
            .u64(14_075_000)
            .s("FT4")
            .s("-10")
            .s("-12");
        w.s("5")
            .s("nice")
            .null()
            .dt(12 * 3_600_000 + 34 * 60_000 + 15_000);
        w.s("").s("ZL1OSC").s("RF72");
        let Message::QsoLogged(q) = parse(&w.0).unwrap() else {
            panic!()
        };
        assert_eq!(
            (q.date_on.as_str(), q.time_on.as_str()),
            ("2026-12-03", "12:34:15")
        );
        assert_eq!(q.time_off, "12:36:45");
        assert_eq!(q.name, "");
        assert_eq!(q.my_grid, "RF72");

        let adif = adif_record(&q);
        assert!(adif.contains("<CALL:5>K1ABC"), "{adif}");
        assert!(adif.contains("<QSO_DATE:8>20261203"));
        assert!(adif.contains("<TIME_ON:6>123415"));
        assert!(adif.contains("<BAND:3>20m"));
        assert!(adif.contains("<MODE:4>MFSK<SUBMODE:3>FT4"));
        assert!(adif.contains("<APP_SHACKSUITE_SOURCE:5>wsjtx<EOR>"));
        let parsed = crate::adif::parse(adif.as_bytes()).unwrap();
        assert_eq!(parsed.records.len(), 1);
        crate::adif::record_to_qso(&parsed.records[0]).unwrap();
    }

    #[test]
    fn logged_adif_and_other_messages() {
        let mut w = W::header(12, "WSJT-X");
        w.s("<adif_ver:5>3.1.0\n<EOH>\n<call:5>K1ABC<EOR>");
        let Message::LoggedAdif { adif, .. } = parse(&w.0).unwrap() else {
            panic!()
        };
        let tagged = tag_adif_source(&adif);
        assert!(
            tagged.ends_with("<APP_SHACKSUITE_SOURCE:5>wsjtx<EOR>"),
            "{tagged}"
        );
        assert_eq!(
            parse(&W::header(6, "WSJT-X").0).unwrap(),
            Message::Close {
                id: "WSJT-X".into()
            }
        );
        assert_eq!(
            parse(&W::header(3, "WSJT-X").0).unwrap(),
            Message::Clear {
                id: "WSJT-X".into()
            }
        );
        assert_eq!(parse(&W::header(9, "WSJT-X").0).unwrap(), Message::Other(9));
    }

    #[test]
    fn bad_datagrams_are_errors_not_panics() {
        assert!(parse(&[]).is_err());
        assert!(parse(b"hello world, this is not it").is_err());
        let mut w = W::header(1, "x");
        w.u64(1);
        assert!(parse(&w.0).is_err());
        // A string claiming to be far longer than the datagram.
        let mut w = W::header(0, "WSJT-X");
        w.u32(3).u32(1_000_000);
        assert_eq!(parse(&w.0).map(|_| ()), Ok(())); // version is lenient
        let mut w = W::default();
        w.u32(MAGIC).u32(3).u32(2).u32(1_000_000);
        assert!(parse(&w.0).is_err());
    }

    #[test]
    fn replies_give_the_decode_back_exactly() {
        let d = Decode {
            id: "WS".into(),
            time_ms: 45_292_500, // 12:34:52.5, an FT4 period
            time: "12:34:52".into(),
            snr: -12,
            dt: 0.3,
            df: 1234,
            mode: "+".into(),
            message: "CQ K1ABC FN42".into(),
            low_confidence: true,
            ..Decode::default()
        };
        let b = reply(&d);
        let mut expected = Vec::new();
        expected.extend(0xADBC_CBDAu32.to_be_bytes());
        expected.extend(2u32.to_be_bytes());
        expected.extend(4u32.to_be_bytes());
        expected.extend(2u32.to_be_bytes());
        expected.extend(b"WS");
        expected.extend(45_292_500u32.to_be_bytes());
        expected.extend((-12i32).to_be_bytes());
        expected.extend(0.3f64.to_bits().to_be_bytes());
        expected.extend(1234u32.to_be_bytes());
        expected.extend(1u32.to_be_bytes());
        expected.extend(b"+");
        expected.extend(13u32.to_be_bytes());
        expected.extend(b"CQ K1ABC FN42");
        expected.extend([1, 0]);
        assert_eq!(b, expected);
        // And it is still a well-formed datagram.
        assert!(matches!(parse(&b), Ok(Message::Other(4))));
    }

    #[test]
    fn highlights_follow_the_chosen_kinds() {
        use crate::awards::Tier;
        let chosen = vec!["dxcc".to_owned(), "slot".to_owned(), "watch".to_owned()];
        assert_eq!(
            highlight_for(Some(Tier::Dxcc), true, &chosen).unwrap().0,
            "dxcc"
        );
        assert_eq!(
            highlight_for(Some(Tier::Slot), true, &chosen).unwrap().0,
            "watch"
        );
        assert_eq!(
            highlight_for(Some(Tier::Slot), false, &chosen).unwrap().0,
            "slot"
        );
        assert!(highlight_for(Some(Tier::DxccUnconfirmed), false, &chosen).is_none());
        assert!(highlight_for(Some(Tier::Worked), false, &chosen).is_none());
        assert!(highlight_for(None, true, &chosen).is_none());
    }

    #[test]
    fn control_datagrams_are_laid_out_as_qt_does() {
        let d = location("WS", "RE78ir");
        assert_eq!(&d[8..12], &11u32.to_be_bytes());
        assert!(d.ends_with(b"\0\0\0\x06RE78ir"));
        // Call, two colours of 11 bytes, then "last period only".
        let on = highlight("WS", "K1ABC", Some((Rgb(255, 0, 0), Rgb(0, 0, 0))));
        let off = highlight("WS", "K1ABC", None);
        assert_eq!(on.len(), off.len());
        let colours = on.len() - 23;
        assert_eq!(on[colours], 1);
        assert_eq!(
            &on[colours + 3..colours + 5],
            &0xffffu16.to_be_bytes(),
            "red, 16 bits"
        );
        assert_eq!(off[colours], 0);
        let d = configure(
            "WS",
            &WsjtxConfigureRequest {
                mode: "FT8".into(),
                dx_call: "K1ABC".into(),
                ..Default::default()
            },
        );
        assert_eq!(&d[8..12], &15u32.to_be_bytes());
        assert_eq!(*d.last().unwrap(), 0, "generate_messages as asked");
    }

    #[test]
    fn highlight_settings_are_checked() {
        let mut s = WsjtxSettings {
            highlight: vec!["DXCC".into(), "dxcc".into()],
            ..Default::default()
        };
        s = s.validated().unwrap();
        assert_eq!(s.highlight, vec!["dxcc"]);
        s.highlight = vec!["everything".into()];
        assert!(s.validated().is_err());
    }

    #[test]
    fn only_cq_and_qrz_invite_a_reply() {
        assert!(invites_reply("CQ K1ABC FN42"));
        assert!(invites_reply("CQ DX K1ABC FN42"));
        assert!(invites_reply("CQDX K1ABC FN42"));
        assert!(invites_reply("QRZ K1ABC FN42"));
        assert!(!invites_reply("K1ABC W9XYZ -07"));
        assert!(!invites_reply("CQK1ABC"));
    }

    #[test]
    fn addressees() {
        assert_eq!(addressee("ZL2CH K1ABC FN42").as_deref(), Some("ZL2CH"));
        assert_eq!(addressee("zl2ch k1abc -12").as_deref(), Some("ZL2CH"));
        assert_eq!(
            addressee("<ZL2CH/P> K1ABC RR73").as_deref(),
            Some("ZL2CH/P")
        );
        assert_eq!(addressee("CQ K1ABC FN42"), None);
        assert_eq!(addressee("CQ DX K1ABC FN42"), None);
        assert_eq!(addressee("TNX BOB 73 GL"), None);
        assert_eq!(addressee("K1ABC RR73; ZL2CH <W9XYZ> -10"), None);
        assert_eq!(addressee("ZL2CH"), None);
    }

    #[test]
    fn senders_across_an_exchange() {
        let s = |m: &str| sender(m);
        let call = |c: &str, g: Option<&str>| Some((c.to_owned(), g.map(str::to_owned)));
        assert_eq!(s("CQ K1ABC FN42"), call("K1ABC", Some("FN42")));
        assert_eq!(s("CQ DX VP8LP GD18"), call("VP8LP", Some("GD18")));
        assert_eq!(s("CQ POTA W1AW/P"), call("W1AW/P", None));
        assert_eq!(s("K1ABC W9XYZ EN37"), call("W9XYZ", Some("EN37")));
        assert_eq!(s("K1ABC W9XYZ R EN37"), call("W9XYZ", Some("EN37")));
        assert_eq!(s("W9XYZ K1ABC -12"), call("K1ABC", None));
        assert_eq!(s("K1ABC W9XYZ R-07"), call("W9XYZ", None));
        assert_eq!(s("K1ABC W9XYZ RRR"), call("W9XYZ", None));
        assert_eq!(s("W9XYZ K1ABC RR73"), call("K1ABC", None));
        assert_eq!(s("K1ABC W9XYZ 73"), call("W9XYZ", None));
        assert_eq!(s("<K1ABC/P> W9XYZ EN37"), call("W9XYZ", Some("EN37")));
        assert_eq!(s("W9XYZ <ZL2CH/P> -03"), call("ZL2CH/P", None));
        assert_eq!(s("cq zl2ch re68"), call("ZL2CH", Some("RE68")));
    }

    #[test]
    fn the_fox_in_a_multi_reply_and_only_the_fox() {
        assert_eq!(
            fox_sender("K1ABC RR73; W9XYZ <VP8TAA> -12").as_deref(),
            Some("VP8TAA")
        );
        assert_eq!(
            fox_sender("K1ABC RR73; W9XYZ VP8TAA -12").as_deref(),
            Some("VP8TAA")
        );
        // The Hounds answered are not the sender.
        assert_ne!(
            fox_sender("VP8TAA RR73; W9XYZ <K1ABC> -12").as_deref(),
            Some("VP8TAA")
        );
        // Ordinary messages are for `sender`: someone calling the DXpedition names it first.
        assert_eq!(fox_sender("VP8TAA ZL1ABC RF68"), None);
        assert_eq!(fox_sender("K1ABC RR73"), None);
    }

    #[test]
    fn messages_that_do_not_say_who_sent_them() {
        for m in [
            "",
            "CQ",
            "CQ <...> FN42",
            "W9XYZ <...> -03",
            "TNX BOB 73 GL",
            "K1ABC RR73; W9XYZ <KH1/KH7Z> -08",
            "1234567890ABCDEF",
        ] {
            assert_eq!(sender(m), None, "{m:?}");
        }
    }

    #[test]
    fn cq_callers() {
        assert_eq!(cq_call("CQ K1ABC FN42").as_deref(), Some("K1ABC"));
        assert_eq!(cq_call("cq dx vp8lp gd18").as_deref(), Some("VP8LP"));
        assert_eq!(cq_call("CQ POTA W1AW/P FN31").as_deref(), Some("W1AW/P"));
        assert_eq!(cq_call("K1ABC ZL1OSC -10"), None);
        assert_eq!(cq_call("CQ"), None);
        assert_eq!(cq_call("CQ <...> FN42"), None);
    }
}
