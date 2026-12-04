//! PSK Reporter: live reports of who is hearing this station.
//!
//! When switched on, the server holds one connection to the live feed at
//! `mqtt.pskreporter.info` (or `SHACK_PSKR_MQTT`, `host:port`) and subscribes only to reports
//! of its own station callsign, as the feed's operators ask: one connection per station,
//! filtered to that station. Reports are kept in memory for two hours, given the receiver's
//! country and position, and pushed to clients as `psk_report` events; the link's state is
//! pushed as `psk_status`. Nothing is stored in the database except the on/off setting.
//!
//! The feed is volunteer-run. The connection identifies itself (`ShackSuite-CALL-xxxx`), uses
//! a 60 second keepalive, and backs off from 5 seconds to 2 minutes between attempts.

use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use rumqttc::{AsyncClient, Event, MqttOptions, Packet, QoS};
use shackcore::pskreporter::{
    CREDIT, DEFAULT_BROKER, KEEP_MINUTES, PskLinkState, PskReport, PskReporterSettings,
    PskReporterStatus, parse_report, topic_for_sender,
};
use sqlx::{Row, SqlitePool};
use tokio::sync::Notify;
use tokio::time::sleep;

use crate::dxcc::Dxcc;
use crate::events::{EventBus, ServerEvent};
use crate::store;

/// The most reports held at once; the oldest go first.
const MAX_REPORTS: usize = 5000;
const FIRST_RETRY: Duration = Duration::from_secs(5);
const LONGEST_RETRY: Duration = Duration::from_secs(120);

/// The settings, from the database.
pub async fn get_settings(pool: &SqlitePool) -> Result<PskReporterSettings, sqlx::Error> {
    let row = sqlx::query("SELECT enabled FROM pskreporter_settings WHERE id = 1")
        .fetch_one(pool)
        .await?;
    Ok(PskReporterSettings {
        enabled: row.try_get::<i64, _>("enabled")? != 0,
    })
}

/// The connection to the feed and the reports received. Cheap to clone.
#[derive(Clone)]
pub struct PskReporter {
    inner: Arc<Inner>,
}

struct Inner {
    db: SqlitePool,
    bus: EventBus,
    dxcc: Dxcc,
    broker: (String, u16),
    status: Mutex<PskReporterStatus>,
    reports: Mutex<Held>,
    /// Wakes the connection when the settings or the station callsign change.
    changed: Notify,
}

#[derive(Default)]
struct Held {
    reports: VecDeque<PskReport>,
    seen: HashSet<u64>,
}

impl Held {
    /// Drops reports older than the keeping time, or beyond the most held.
    fn trim(&mut self, now: i64) {
        let oldest = now - i64::from(KEEP_MINUTES) * 60;
        while let Some(front) = self.reports.front() {
            if front.unix >= oldest && self.reports.len() <= MAX_REPORTS {
                break;
            }
            let gone = self.reports.pop_front().map(|r| r.sequence);
            if let Some(sq) = gone {
                self.seen.remove(&sq);
            }
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Splits `host:port`, with the feed's usual port if none is given.
pub fn broker_address(text: &str) -> (String, u16) {
    match text.trim().rsplit_once(':') {
        Some((host, port)) if port.parse::<u16>().is_ok() => {
            (host.to_owned(), port.parse().unwrap_or(1883))
        }
        _ => (text.trim().to_owned(), 1883),
    }
}

impl PskReporter {
    /// Starts following the feed at the default address, or `SHACK_PSKR_MQTT` if set.
    pub fn start(db: SqlitePool, bus: EventBus, dxcc: Dxcc) -> Self {
        let broker = std::env::var("SHACK_PSKR_MQTT").unwrap_or_else(|_| DEFAULT_BROKER.into());
        Self::start_with(db, bus, dxcc, broker_address(&broker))
    }

    /// As [`start`](Self::start), with the feed at `broker` (for tests).
    pub fn start_with(db: SqlitePool, bus: EventBus, dxcc: Dxcc, broker: (String, u16)) -> Self {
        let inner = Arc::new(Inner {
            db,
            bus,
            dxcc,
            broker,
            status: Mutex::new(PskReporterStatus {
                state: PskLinkState::Off,
                callsign: None,
                message: None,
                reports: 0,
                last_report: None,
                credit: CREDIT.into(),
            }),
            reports: Mutex::new(Held::default()),
            changed: Notify::new(),
        });
        tokio::spawn(run(inner.clone()));
        Self { inner }
    }

    pub fn status(&self) -> PskReporterStatus {
        let mut status = lock(&self.inner.status).clone();
        status.reports = lock(&self.inner.reports).reports.len();
        status
    }

    /// Reports from the last `minutes`, newest first.
    pub fn reports(&self, minutes: u32) -> Vec<PskReport> {
        let now = now_unix();
        let since = now - i64::from(minutes.min(KEEP_MINUTES)) * 60;
        let mut held = lock(&self.inner.reports);
        held.trim(now);
        let mut list: Vec<PskReport> = held
            .reports
            .iter()
            .filter(|r| r.unix >= since)
            .cloned()
            .collect();
        // They are held in the order they arrived, which isn't quite the order they were made.
        list.sort_by(|a, b| b.unix.cmp(&a.unix).then(b.sequence.cmp(&a.sequence)));
        list
    }

    /// Saves the settings and connects or disconnects to match.
    pub async fn apply(&self, settings: &PskReporterSettings) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE pskreporter_settings SET enabled = ? WHERE id = 1")
            .bind(i64::from(settings.enabled))
            .execute(&self.inner.db)
            .await?;
        self.station_changed();
        Ok(())
    }

    /// Tells the connection the station callsign may have changed.
    pub fn station_changed(&self) {
        self.inner.changed.notify_one();
    }
}

impl Inner {
    fn set_status(&self, state: PskLinkState, callsign: Option<&str>, message: Option<String>) {
        let snapshot = {
            let mut status = lock(&self.status);
            status.state = state;
            status.callsign = callsign.map(str::to_owned);
            status.message = message;
            status.reports = lock(&self.reports).reports.len();
            status.clone()
        };
        self.bus.publish(ServerEvent::PskStatus(Box::new(snapshot)));
    }

    /// The callsign to follow, if the feed is switched on and the station has one.
    async fn wanted(&self) -> Result<Option<String>, sqlx::Error> {
        if !get_settings(&self.db).await?.enabled {
            return Ok(None);
        }
        Ok(store::get_station(&self.db)
            .await?
            .map(|s| s.callsign.trim().to_ascii_uppercase())
            .filter(|c| !c.is_empty()))
    }

    async fn receive(&self, payload: &[u8]) {
        let mut report = match parse_report(payload) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("PSK Reporter: unreadable report: {e}");
                return;
            }
        };
        if let Ok(table) = self.dxcc.table().await {
            let entity = table.as_deref().and_then(|t| t.lookup(&report.receiver));
            report.country = entity.map(|e| e.name.clone());
            report.position =
                shackcore::geo::Position::best(report.receiver_grid.as_deref(), entity);
        }
        {
            let mut held = lock(&self.reports);
            if !held.seen.insert(report.sequence) {
                return; // overlapping subscriptions deliver duplicates
            }
            held.reports.push_back(report.clone());
            held.trim(now_unix());
        }
        {
            // Reports can arrive out of order: keep the newest. ISO times sort as text.
            let mut status = lock(&self.status);
            if status
                .last_report
                .as_deref()
                .is_none_or(|t| report.time.as_str() > t)
            {
                status.last_report = Some(report.time.clone());
            }
        }
        self.bus.publish(ServerEvent::PskReport(Box::new(report)));
    }
}

async fn run(inner: Arc<Inner>) {
    let mut wait = FIRST_RETRY;
    loop {
        let call = match inner.wanted().await {
            Ok(call) => call,
            Err(e) => {
                eprintln!("PSK Reporter: could not read the settings: {e}");
                None
            }
        };
        let Some(call) = call else {
            let state = match get_settings(&inner.db).await {
                Ok(s) if s.enabled => PskLinkState::NoCallsign,
                _ => PskLinkState::Off,
            };
            inner.set_status(state, None, None);
            inner.changed.notified().await;
            continue;
        };

        inner.set_status(PskLinkState::Connecting, Some(&call), None);
        let outcome = tokio::select! {
            outcome = follow(&inner, &call) => Some(outcome),
            () = inner.changed.notified() => None,
        };
        match outcome {
            // The settings or callsign changed: start again at once.
            None => wait = FIRST_RETRY,
            Some(Followed { connected, error }) => {
                if connected {
                    wait = FIRST_RETRY;
                }
                inner.set_status(PskLinkState::Retrying, Some(&call), Some(error));
                tokio::select! {
                    () = sleep(wait) => {}
                    () = inner.changed.notified() => wait = FIRST_RETRY,
                }
                wait = (wait * 2).min(LONGEST_RETRY);
            }
        }
    }
}

struct Followed {
    /// Whether the connection got as far as being accepted.
    connected: bool,
    error: String,
}

/// Connects, subscribes and receives until the connection fails.
async fn follow(inner: &Arc<Inner>, call: &str) -> Followed {
    let suffix: u16 = rand_suffix();
    let id = format!("ShackSuite-{}-{suffix:04x}", call.replace(['+', '#'], ""));
    let mut options = MqttOptions::new(id, inner.broker.0.clone(), inner.broker.1);
    options.set_keep_alive(Duration::from_secs(60));
    options.set_clean_session(true);
    let (client, mut events) = AsyncClient::new(options, 16);
    let topic = topic_for_sender(call);
    let mut connected = false;
    loop {
        match events.poll().await {
            Ok(Event::Incoming(Packet::ConnAck(_))) => {
                connected = true;
                if let Err(e) = client.subscribe(topic.clone(), QoS::AtMostOnce).await {
                    return Followed {
                        connected,
                        error: format!("could not subscribe: {e}"),
                    };
                }
            }
            Ok(Event::Incoming(Packet::SubAck(_))) => {
                inner.set_status(PskLinkState::Connected, Some(call), None);
            }
            Ok(Event::Incoming(Packet::Publish(p))) => inner.receive(&p.payload).await,
            Ok(_) => {}
            Err(e) => {
                return Followed {
                    connected,
                    error: format!("{}:{}: {e}", inner.broker.0, inner.broker.1),
                };
            }
        }
    }
}

/// A number that differs between runs and between copies of the server, so two never share
/// a client id (the feed drops the older of two connections with the same id).
fn rand_suffix() -> u16 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    ((nanos ^ std::process::id().rotate_left(16)) % 0xffff) as u16
}
