//! Live propagation: paths between stations hearing each other, for the map's propagation
//! layer (see `shackcore::propagation`).
//!
//! One task listens on the event bus for new cluster spots, WSJT-X decodes and PSK Reporter
//! reports of this station, and records each as a path. When switched on, a second task
//! follows PSK Reporter's worldwide feed (the same MQTT server as `pskreporter.rs`, subscribed
//! to `pskr/filter/v2/{band}/#` for each chosen band) and records every report in it. Paths are
//! kept in memory for three hours, grouped by band and square, and pruned every minute.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use rumqttc::{AsyncClient, Event, MqttOptions, Packet, QoS};
use shackcore::geo::Position;
use shackcore::propagation::{
    GlobalFeedStatus, PathEnd, PathQuery, PathReport, PathSource, PathStore, PropPath,
    PropSettings, snr_in_comment,
};
use shackcore::pskreporter::parse_report;
use shackcore::spot::band_for_khz;
use shackcore::wsjtx::Decode;
use sqlx::{Row, SqlitePool};
use tokio::sync::{Notify, broadcast};
use tokio::time::sleep;

use crate::dxcc::Dxcc;
use crate::events::{EventBus, ServerEvent};
use crate::store;

#[derive(Clone)]
pub struct Propagation {
    inner: Arc<Inner>,
}

struct Inner {
    db: SqlitePool,
    dxcc: Dxcc,
    broker: (String, u16),
    store: Mutex<PathStore>,
    settings: Mutex<PropSettings>,
    feed: Mutex<GlobalFeedStatus>,
    /// Arrival times of worldwide reports in the last minute, for the rate shown.
    arrivals: Mutex<VecDeque<i64>>,
    changed: Notify,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

pub async fn get_settings(pool: &SqlitePool) -> Result<PropSettings, sqlx::Error> {
    let row = sqlx::query("SELECT global, global_bands FROM propagation_settings WHERE id = 1")
        .fetch_one(pool)
        .await?;
    let bands: String = row.try_get("global_bands")?;
    Ok(PropSettings {
        global: row.try_get::<i64, _>("global")? != 0,
        global_bands: serde_json::from_str(&bands).unwrap_or_default(),
    }
    .validated())
}

impl Propagation {
    /// Starts listening on the bus, and following the worldwide feed when switched on, at the
    /// PSK Reporter MQTT server (or `SHACK_PSKR_MQTT`).
    pub fn start(db: SqlitePool, bus: EventBus, dxcc: Dxcc) -> Self {
        let broker = std::env::var("SHACK_PSKR_MQTT")
            .unwrap_or_else(|_| shackcore::pskreporter::DEFAULT_BROKER.into());
        Self::start_with(db, bus, dxcc, crate::pskreporter::broker_address(&broker))
    }

    /// As [`start`](Self::start), with the feed at `broker` (for tests).
    pub fn start_with(db: SqlitePool, bus: EventBus, dxcc: Dxcc, broker: (String, u16)) -> Self {
        let inner = Arc::new(Inner {
            db,
            dxcc,
            broker,
            store: Mutex::new(PathStore::default()),
            settings: Mutex::new(PropSettings {
                global: false,
                global_bands: vec![],
            }),
            feed: Mutex::new(GlobalFeedStatus {
                state: "off".into(),
                ..Default::default()
            }),
            arrivals: Mutex::new(VecDeque::new()),
            changed: Notify::new(),
        });
        let events = bus.subscribe();
        tokio::spawn(listen(inner.clone(), events));
        tokio::spawn(global_feed(inner.clone()));
        let pruning = inner.clone();
        tokio::spawn(async move {
            loop {
                sleep(Duration::from_secs(60)).await;
                lock(&pruning.store).prune(now_unix());
            }
        });
        Self { inner }
    }

    pub fn record(&self, report: PathReport) {
        lock(&self.inner.store).add(report);
    }

    pub fn paths(&self, query: &PathQuery) -> Vec<PropPath> {
        lock(&self.inner.store).paths(query, now_unix())
    }

    pub fn settings(&self) -> PropSettings {
        lock(&self.inner.settings).clone()
    }

    pub fn feed_status(&self) -> GlobalFeedStatus {
        let mut status = lock(&self.inner.feed).clone();
        let since = now_unix() - 60;
        let mut arrivals = lock(&self.inner.arrivals);
        while arrivals.front().is_some_and(|t| *t < since) {
            arrivals.pop_front();
        }
        status.per_minute = arrivals.len() as u32;
        status
    }

    pub async fn put_settings(&self, settings: PropSettings) -> Result<PropSettings, sqlx::Error> {
        let settings = settings.validated();
        sqlx::query("UPDATE propagation_settings SET global = ?, global_bands = ? WHERE id = 1")
            .bind(i64::from(settings.global))
            .bind(serde_json::to_string(&settings.global_bands).unwrap_or_else(|_| "[]".into()))
            .execute(&self.inner.db)
            .await?;
        *lock(&self.inner.settings) = settings.clone();
        self.inner.changed.notify_waiters();
        Ok(settings)
    }
}

/// A callsign without a skimmer's `-#`, an SSID (`-2`) or a portable part, for finding its
/// country.
fn base_call(call: &str) -> &str {
    let call = call.split('-').next().unwrap_or(call);
    call.split('/')
        .filter(|p| p.chars().any(|c| c.is_ascii_digit()))
        .max_by_key(|p| p.len())
        .unwrap_or(call)
}

/// What the bus listener remembers between events.
#[derive(Default)]
struct Context {
    /// WSJT-X's dial frequency, for the band of its decodes.
    dial_hz: Option<u64>,
    /// WSJT-X's own callsign and locator.
    de_call: Option<String>,
    de_grid: Option<String>,
    /// Where stations heard sending a locator are, for the other end of a QSO between two of
    /// them. At most a few thousand; cleared when it grows past that.
    places: HashMap<String, (f64, f64)>,
    /// The station's own position, re-read now and then.
    home: Option<(f64, f64, String)>,
    home_read: i64,
}

async fn listen(inner: Arc<Inner>, mut events: broadcast::Receiver<ServerEvent>) {
    let mut ctx = Context::default();
    loop {
        let event = match events.recv().await {
            Ok(e) => e,
            Err(broadcast::error::RecvError::Lagged(_)) => continue,
            Err(broadcast::error::RecvError::Closed) => return,
        };
        let now = now_unix();
        if now - ctx.home_read > 120 {
            ctx.home_read = now;
            ctx.home = match store::get_station(&inner.db).await {
                Ok(Some(s)) => s
                    .grid_square
                    .as_deref()
                    .and_then(Position::from_grid)
                    .map(|p| (p.lat, p.lon, s.callsign.trim().to_ascii_uppercase())),
                _ => None,
            };
        }
        match event {
            ServerEvent::WsjtxStatus(link) => {
                if let Some(s) = &link.status {
                    ctx.dial_hz = Some(s.dial_freq_hz).filter(|f| *f > 0);
                    ctx.de_call =
                        Some(s.de_call.trim().to_ascii_uppercase()).filter(|c| !c.is_empty());
                    ctx.de_grid = Some(s.de_grid.trim().to_owned()).filter(|g| !g.is_empty());
                }
            }
            ServerEvent::Spot(spot) => {
                let Some(dx) = spot.position.as_ref() else {
                    continue;
                };
                let Some(band) = spot.band.clone() else {
                    continue;
                };
                let spotter = spot.spotter.clone().unwrap_or_default();
                if spotter.is_empty() {
                    continue;
                }
                let at = match spot.spotter_grid.as_deref().and_then(Position::from_grid) {
                    Some(p) => Some((p.lat, p.lon)),
                    None => inner.dxcc.table().await.ok().and_then(|t| {
                        t.as_deref()
                            .and_then(|t| t.lookup(base_call(&spotter)))
                            .map(|e| (e.lat, e.lon))
                    }),
                };
                let Some((lat, lon)) = at else { continue };
                let unix = parse_iso(&spot.spot_time).unwrap_or(now).min(now);
                inner.store_add(PathReport {
                    band,
                    mode: spot.mode.clone(),
                    tx: PathEnd {
                        call: spot.dx_call.clone(),
                        lat: dx.lat,
                        lon: dx.lon,
                    },
                    rx: PathEnd {
                        call: spotter,
                        lat,
                        lon,
                    },
                    snr: spot.comment.as_deref().and_then(snr_in_comment),
                    unix,
                    source: PathSource::Cluster,
                    qso: false,
                });
            }
            ServerEvent::WsjtxDecode(decode) => decoded(&inner, &mut ctx, &decode, now).await,
            ServerEvent::PskReport(report) => {
                // A report of this station's own signal: it is the sender.
                let (Some(rx), Some(band)) = (report.position.as_ref(), report.band.clone()) else {
                    continue;
                };
                let me = report
                    .sender_grid
                    .as_deref()
                    .and_then(Position::from_grid)
                    .map(|p| (p.lat, p.lon))
                    .or_else(|| ctx.home.as_ref().map(|h| (h.0, h.1)));
                let Some((lat, lon)) = me else { continue };
                inner.store_add(PathReport {
                    band,
                    mode: report.mode.clone(),
                    tx: PathEnd {
                        call: report.sender.clone(),
                        lat,
                        lon,
                    },
                    rx: PathEnd {
                        call: report.receiver.clone(),
                        lat: rx.lat,
                        lon: rx.lon,
                    },
                    snr: report.snr,
                    unix: report.unix.min(now),
                    source: PathSource::Pskreporter,
                    qso: false,
                });
            }
            _ => {}
        }
    }
}

/// A WSJT-X decode: this station heard the sender; and if the message is one of two other
/// stations in QSO, they hear each other.
async fn decoded(inner: &Inner, ctx: &mut Context, decode: &Decode, now: i64) {
    if decode.off_air {
        return;
    }
    let Some(band) = ctx.dial_hz.and_then(|hz| band_for_khz(hz as f64 / 1000.0)) else {
        return;
    };
    let Some(heard) = decode.heard.as_ref() else {
        return;
    };
    let Some(pos) = heard.position.as_ref() else {
        return;
    };
    if heard.grid.is_some() {
        if ctx.places.len() > 5000 {
            ctx.places.clear();
        }
        ctx.places.insert(heard.call.clone(), (pos.lat, pos.lon));
    }
    let me = ctx
        .de_grid
        .as_deref()
        .and_then(Position::from_grid)
        .map(|p| (p.lat, p.lon, ctx.de_call.clone().unwrap_or_default()))
        .or_else(|| ctx.home.clone());
    let sender = PathEnd {
        call: heard.call.clone(),
        lat: pos.lat,
        lon: pos.lon,
    };
    if let Some((lat, lon, call)) = me {
        inner.store_add(PathReport {
            band: band.to_owned(),
            mode: Some(decode.mode.clone()).filter(|m| !m.is_empty()),
            tx: sender.clone(),
            rx: PathEnd { call, lat, lon },
            snr: Some(decode.snr),
            unix: now,
            source: PathSource::Wsjtx,
            qso: false,
        });
    }
    // "K1ABC JA1XYZ R-12": JA1XYZ is sending to K1ABC, and heard it at -12 dB.
    let words: Vec<&str> = decode.message.split_whitespace().collect();
    let Some(first) = words.first().map(|w| w.trim_matches(['<', '>'])) else {
        return;
    };
    let mine = ctx.de_call.as_deref().unwrap_or("");
    if ["CQ", "QRZ", "DE"].contains(&first)
        || words.len() < 2
        || first == mine
        || heard.call == mine
    {
        return;
    }
    let addressee = first.to_ascii_uppercase();
    let at = match ctx.places.get(&addressee) {
        Some(p) => Some(*p),
        None => inner.dxcc.table().await.ok().and_then(|t| {
            t.as_deref()
                .and_then(|t| t.lookup(&addressee))
                .map(|e| (e.lat, e.lon))
        }),
    };
    let Some((lat, lon)) = at else { return };
    let report = words.get(2).and_then(|w| {
        let w = w.trim_start_matches('R');
        (w.starts_with('-') || w.starts_with('+'))
            .then(|| w.parse::<i32>().ok())
            .flatten()
    });
    inner.store_add(PathReport {
        band: band.to_owned(),
        mode: Some(decode.mode.clone()).filter(|m| !m.is_empty()),
        tx: PathEnd {
            call: addressee,
            lat,
            lon,
        },
        rx: sender,
        snr: report,
        unix: now,
        source: PathSource::Wsjtx,
        qso: true,
    });
}

impl Inner {
    fn store_add(&self, report: PathReport) {
        lock(&self.store).add(report);
    }

    fn set_feed(&self, state: &str, message: Option<String>) {
        let mut feed = lock(&self.feed);
        feed.state = state.into();
        feed.message = message;
    }
}

/// Seconds since 1970 from `YYYY-MM-DDTHH:MM[:SS]…`.
fn parse_iso(text: &str) -> Option<i64> {
    let date = text.get(..10)?;
    let mut d = date.split('-');
    let (y, m, day): (i64, i64, i64) = (
        d.next()?.parse().ok()?,
        d.next()?.parse().ok()?,
        d.next()?.parse().ok()?,
    );
    let h: i64 = text.get(11..13)?.parse().ok()?;
    let min: i64 = text.get(14..16)?.parse().ok()?;
    let s: i64 = text.get(17..19).and_then(|s| s.parse().ok()).unwrap_or(0);
    // Days from civil (Howard Hinnant)
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + h * 3600 + min * 60 + s)
}

/// Follows PSK Reporter's worldwide feed for the chosen bands while switched on.
async fn global_feed(inner: Arc<Inner>) {
    match get_settings(&inner.db).await {
        Ok(s) => *lock(&inner.settings) = s,
        Err(e) => eprintln!("Propagation: could not read the settings: {e}"),
    }
    let mut wait = Duration::from_secs(5);
    loop {
        let settings = lock(&inner.settings).clone();
        if !settings.global || settings.global_bands.is_empty() {
            inner.set_feed("off", None);
            inner.changed.notified().await;
            continue;
        }
        inner.set_feed("connecting", None);
        let outcome = tokio::select! {
            error = follow(&inner, &settings.global_bands) => Some(error),
            () = inner.changed.notified() => None,
        };
        match outcome {
            None => wait = Duration::from_secs(5),
            Some((connected, error)) => {
                if connected {
                    wait = Duration::from_secs(5);
                }
                inner.set_feed("retrying", Some(error));
                tokio::select! {
                    () = sleep(wait) => {}
                    () = inner.changed.notified() => wait = Duration::from_secs(5),
                }
                wait = (wait * 2).min(Duration::from_secs(120));
            }
        }
    }
}

async fn follow(inner: &Arc<Inner>, bands: &[String]) -> (bool, String) {
    let suffix = (now_unix() as u64 ^ u64::from(std::process::id())) % 0xffff;
    let mut options = MqttOptions::new(
        format!("ShackSuite-prop-{suffix:04x}"),
        inner.broker.0.clone(),
        inner.broker.1,
    );
    options.set_keep_alive(Duration::from_secs(60));
    options.set_clean_session(true);
    options.set_max_packet_size(64 * 1024, 64 * 1024);
    let (client, mut events) = AsyncClient::new(options, 256);
    let mut connected = false;
    loop {
        match events.poll().await {
            Ok(Event::Incoming(Packet::ConnAck(_))) => {
                connected = true;
                for band in bands {
                    let topic = format!("pskr/filter/v2/{band}/#");
                    if let Err(e) = client.subscribe(topic, QoS::AtMostOnce).await {
                        return (connected, format!("could not subscribe: {e}"));
                    }
                }
            }
            Ok(Event::Incoming(Packet::SubAck(_))) => inner.set_feed("connected", None),
            Ok(Event::Incoming(Packet::Publish(p))) => {
                let Ok(r) = parse_report(&p.payload) else {
                    continue;
                };
                let tx = r.sender_grid.as_deref().and_then(Position::from_grid);
                let rx = r.receiver_grid.as_deref().and_then(Position::from_grid);
                let (Some(tx), Some(rx), Some(band)) = (tx, rx, r.band.clone()) else {
                    continue;
                };
                let now = now_unix();
                lock(&inner.arrivals).push_back(now);
                inner.store_add(PathReport {
                    band,
                    mode: r.mode,
                    tx: PathEnd {
                        call: r.sender,
                        lat: tx.lat,
                        lon: tx.lon,
                    },
                    rx: PathEnd {
                        call: r.receiver,
                        lat: rx.lat,
                        lon: rx.lon,
                    },
                    snr: r.snr,
                    unix: r.unix.min(now),
                    source: PathSource::Pskreporter,
                    qso: false,
                });
            }
            Ok(_) => {}
            Err(e) => {
                return (
                    connected,
                    format!("{}:{}: {e}", inner.broker.0, inner.broker.1),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_and_times() {
        assert_eq!(base_call("W3LPL-#"), "W3LPL");
        assert_eq!(base_call("DL1ABC-2"), "DL1ABC");
        assert_eq!(base_call("VP8/G4ABC"), "G4ABC");
        assert_eq!(parse_iso("1970-01-02T00:00:00Z"), Some(86_400));
        assert_eq!(parse_iso("2026-12-05T01:02:03"), Some(1_796_432_523));
        assert_eq!(parse_iso("bad"), None);
    }
}
