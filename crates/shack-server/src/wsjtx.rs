//! Listens for WSJT-X's UDP messages: keeps track of what it is doing, passes its decodes to
//! clients, and records the QSOs it logs.

use std::collections::{HashMap, VecDeque};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use shackcore::adif;
use shackcore::spot::band_for_khz;
use shackcore::wsjtx::{
    self, Decode, ListenerState, Message, QsoLogged, QsoLoggedEvent, WsjtxLink, WsjtxSettings,
    WsjtxStatus,
};
use sqlx::{Row, SqlitePool};
use tokio::net::UdpSocket;
use tokio::sync::Notify;
use tokio::time::sleep;

use crate::dxcc::{Dxcc, Station};
use crate::events::{EventBus, ServerEvent};
use crate::store::{self, ImportOptions};

/// WSJT-X sends a heartbeat every 15 seconds; this much silence means it has gone.
const CONNECTED_FOR: Duration = Duration::from_secs(40);
/// How many decodes are kept for clients that open the screen later.
const KEEP_DECODES: usize = 300;
/// How long to wait for WSJT-X's own ADIF record before building one from the QSO message.
const ADIF_GRACE: Duration = Duration::from_millis(1500);
const RETRY_BIND: Duration = Duration::from_secs(10);
/// How many stations' locators are remembered. A CQ or a reply carries the locator but the
/// reports and sign-offs that follow don't, so the locator is kept to place those too.
/// Past this many the memory is cleared and starts again, which only costs a few positions.
const KEEP_GRIDS: usize = 5000;
/// When asked to call a station, a CQ from it this recent is answered in preference to its
/// latest message, because WSJT-X starts calling by itself only in reply to a CQ.
const PREFER_CQ_WITHIN: Duration = Duration::from_secs(120);

/// Reads the settings (the row always exists; migration 0005 creates it).
pub async fn get_settings(pool: &SqlitePool) -> Result<WsjtxSettings, sqlx::Error> {
    let row = sqlx::query("SELECT * FROM wsjtx_settings WHERE id = 1")
        .fetch_one(pool)
        .await?;
    Ok(WsjtxSettings {
        enabled: row.try_get::<i64, _>("enabled")? != 0,
        bind_address: row.try_get("bind_address")?,
        port: u16::try_from(row.try_get::<i64, _>("port")?).unwrap_or(2237),
    })
}

async fn put_settings(pool: &SqlitePool, s: &WsjtxSettings) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE wsjtx_settings SET enabled = ?, bind_address = ?, port = ? WHERE id = 1")
        .bind(i64::from(s.enabled))
        .bind(&s.bind_address)
        .bind(i64::from(s.port))
        .execute(pool)
        .await?;
    Ok(())
}

#[derive(Default)]
struct Link {
    listener: ListenerState,
    message: Option<String>,
    heard: Option<Instant>,
    heard_iso: Option<String>,
    closed: bool,
    version: Option<String>,
    program: Option<String>,
    status: Option<WsjtxStatus>,
    /// The `connected` value last sent to clients, so a change can be announced.
    announced: bool,
}

impl Link {
    fn connected(&self) -> bool {
        !self.closed && self.heard.is_some_and(|t| t.elapsed() < CONNECTED_FOR)
    }

    fn snapshot(&self) -> WsjtxLink {
        WsjtxLink {
            listener: self.listener,
            message: self.message.clone(),
            connected: self.connected(),
            last_heard: self.heard_iso.clone(),
            version: self.version.clone(),
            program: self.program.clone(),
            status: self.status.clone(),
        }
    }
}

struct Inner {
    db: SqlitePool,
    bus: EventBus,
    dxcc: Dxcc,
    link: Mutex<Link>,
    /// Recent decodes, oldest first, with when each arrived.
    decodes: Mutex<VecDeque<(Instant, Decode)>>,
    /// The socket in use, while listening, so replies can be sent from it.
    socket: Mutex<Option<Arc<UdpSocket>>>,
    /// Where each WSJT-X instance (by its id) sends from: replies go back there.
    peers: Mutex<HashMap<String, SocketAddr>>,
    /// The latest locator heard from each station.
    grids: Mutex<HashMap<String, String>>,
    /// When WSJT-X's own ADIF record last arrived.
    last_adif: Mutex<Option<Instant>>,
    /// Wakes the listener when the settings change.
    changed: Notify,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Inner {
    fn publish_link(&self) {
        let snapshot = {
            let mut link = lock(&self.link);
            link.announced = link.connected();
            link.snapshot()
        };
        self.bus
            .publish(ServerEvent::WsjtxStatus(Box::new(snapshot)));
    }

    fn set_listener(&self, state: ListenerState, message: Option<String>) {
        {
            let mut link = lock(&self.link);
            link.listener = state;
            link.message = message;
        }
        self.publish_link();
    }
}

/// Handle to the WSJT-X listener.
#[derive(Clone)]
pub struct WsjtxHandle {
    inner: Arc<Inner>,
}

impl WsjtxHandle {
    /// Starts listening as the settings say. Needs a running Tokio runtime.
    pub fn start(db: SqlitePool, bus: EventBus, dxcc: Dxcc) -> Self {
        let inner = Arc::new(Inner {
            db,
            bus,
            dxcc,
            link: Mutex::default(),
            decodes: Mutex::default(),
            socket: Mutex::default(),
            peers: Mutex::default(),
            grids: Mutex::default(),
            last_adif: Mutex::default(),
            changed: Notify::new(),
        });
        tokio::spawn(run(inner.clone()));
        Self { inner }
    }

    pub fn status(&self) -> WsjtxLink {
        lock(&self.inner.link).snapshot()
    }

    /// Recent decodes, newest first.
    pub fn decodes(&self) -> Vec<Decode> {
        lock(&self.inner.decodes)
            .iter()
            .rev()
            .map(|(_, d)| d.clone())
            .collect()
    }

    /// Asks WSJT-X to call a station it has decoded, as if the operator had double-clicked
    /// the station's message. Answers a recent CQ from the station if there is one, otherwise
    /// its latest message. Returns the decode replied to.
    pub async fn call(&self, call: &str) -> Result<Decode, CallError> {
        let call = call.trim().to_ascii_uppercase();
        let socket = lock(&self.inner.socket)
            .clone()
            .ok_or(CallError::NotListening)?;
        if !lock(&self.inner.link).connected() {
            return Err(CallError::NotConnected);
        }
        let decode = {
            let decodes = lock(&self.inner.decodes);
            let from_station = || {
                decodes
                    .iter()
                    .rev()
                    .filter(|(_, d)| d.heard.as_ref().is_some_and(|h| h.call == call))
            };
            let recent_cq = from_station()
                .take_while(|(at, _)| at.elapsed() < PREFER_CQ_WITHIN)
                .find(|(_, d)| wsjtx::invites_reply(&d.message));
            recent_cq
                .or_else(|| from_station().next())
                .map(|(_, d)| d.clone())
                .ok_or(CallError::NotHeard)?
        };
        let peer = lock(&self.inner.peers)
            .get(&decode.id)
            .copied()
            .ok_or(CallError::NotConnected)?;
        socket
            .send_to(&wsjtx::reply(&decode), peer)
            .await
            .map_err(|e| CallError::Send(e.to_string()))?;
        Ok(decode)
    }

    /// Stores new settings and makes the listener use them.
    pub async fn apply(&self, settings: &WsjtxSettings) -> Result<(), sqlx::Error> {
        put_settings(&self.inner.db, settings).await?;
        self.inner.changed.notify_one();
        Ok(())
    }
}

/// Why a station couldn't be called.
#[derive(Debug)]
pub enum CallError {
    /// The listener is off or couldn't open its port.
    NotListening,
    /// WSJT-X hasn't been heard from recently.
    NotConnected,
    /// No decode from the station since WSJT-X last cleared its Band Activity window.
    NotHeard,
    /// The datagram couldn't be sent.
    Send(String),
}

impl std::fmt::Display for CallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotListening => f.write_str("the WSJT-X listener is not running"),
            Self::NotConnected => f.write_str("WSJT-X (or WS) is not connected"),
            Self::NotHeard => f.write_str(
                "that station hasn't been decoded since the Band Activity window was last cleared",
            ),
            Self::Send(e) => write!(f, "could not send to WSJT-X: {e}"),
        }
    }
}

async fn run(inner: Arc<Inner>) {
    loop {
        let settings = get_settings(&inner.db).await.unwrap_or_default();
        if !settings.enabled {
            inner.set_listener(ListenerState::Disabled, None);
            inner.changed.notified().await;
            continue;
        }
        let address = format!("{}:{}", settings.bind_address, settings.port);
        match UdpSocket::bind(&address).await {
            Ok(socket) => {
                let socket = Arc::new(socket);
                *lock(&inner.socket) = Some(socket.clone());
                inner.set_listener(ListenerState::Listening, Some(address));
                listen(&inner, &socket).await;
                *lock(&inner.socket) = None;
            }
            Err(e) => {
                inner.set_listener(
                    ListenerState::Error,
                    Some(format!("could not listen on {address}: {e}")),
                );
                tokio::select! {
                    () = inner.changed.notified() => {}
                    () = sleep(RETRY_BIND) => {}
                }
            }
        }
    }
}

/// Handles datagrams until the settings change.
async fn listen(inner: &Arc<Inner>, socket: &UdpSocket) {
    let mut buf = vec![0u8; 65_535];
    loop {
        tokio::select! {
            () = inner.changed.notified() => return,
            () = sleep(Duration::from_secs(5)) => {
                // Announce WSJT-X going quiet.
                let flipped = {
                    let link = lock(&inner.link);
                    link.connected() != link.announced
                };
                if flipped {
                    inner.publish_link();
                }
            }
            received = socket.recv_from(&mut buf) => {
                let Ok((len, from)) = received else { continue };
                if let Ok(message) = wsjtx::parse(&buf[..len]) {
                    if let Some(id) = message.id() {
                        lock(&inner.peers).insert(id.to_owned(), from);
                    }
                    handle(inner, message).await;
                }
            }
        }
    }
}

async fn handle(inner: &Arc<Inner>, message: Message) {
    {
        let mut link = lock(&inner.link);
        link.heard = Some(Instant::now());
        link.heard_iso = Some(utc_now());
        link.closed = matches!(message, Message::Close { .. });
    }
    match message {
        Message::Heartbeat(h) => {
            {
                let mut link = lock(&inner.link);
                link.version = Some(h.version);
                link.program = Some(h.id);
            }
            inner.publish_link();
        }
        Message::Status(s) => {
            {
                let mut link = lock(&inner.link);
                link.program = Some(s.id.clone());
                link.status = Some(s);
            }
            inner.publish_link();
        }
        Message::Close { .. } => inner.publish_link(),
        Message::Decode(mut d) => {
            let (band, mode, de_call) = {
                let link = lock(&inner.link);
                link.status.as_ref().map_or((None, None, None), |s| {
                    (
                        band_for_khz(s.dial_freq_hz as f64 / 1e3).map(str::to_owned),
                        Some(s.mode.clone()).filter(|m| !m.is_empty()),
                        Some(s.de_call.trim().to_ascii_uppercase()).filter(|c| !c.is_empty()),
                    )
                })
            };
            d.to_me = addressed_to_me(inner, &d, de_call.as_deref()).await;
            if let Some(heard) = d.heard.as_mut() {
                // Remember a locator the station gives; use the remembered one when it doesn't.
                {
                    let mut grids = lock(&inner.grids);
                    match &heard.grid {
                        Some(grid) => {
                            if grids.len() >= KEEP_GRIDS && !grids.contains_key(&heard.call) {
                                grids.clear();
                            }
                            grids.insert(heard.call.clone(), grid.clone());
                        }
                        None => heard.grid = grids.get(&heard.call).cloned(),
                    }
                }
                if let Ok(standing) = inner
                    .dxcc
                    .stand(Station {
                        call: &heard.call,
                        band: band.as_deref(),
                        mode: mode.as_deref(),
                        grid: heard.grid.as_deref(),
                        comment: None,
                    })
                    .await
                {
                    heard.status = Some(standing.status);
                    heard.country = standing.country;
                    heard.needs = standing.needs;
                    heard.tier = Some(standing.tier);
                }
                heard.position = inner
                    .dxcc
                    .position(&heard.call, heard.grid.as_deref())
                    .await
                    .ok()
                    .flatten();
            }
            // A CQ's caller is the station heard, so its status is already known.
            if let Some(call) = d.cq_call.clone() {
                match d.heard.as_ref().filter(|h| h.call == call) {
                    Some(heard) => {
                        d.status = heard.status;
                        d.country = heard.country.clone();
                    }
                    None => {
                        if let Ok(standing) = inner
                            .dxcc
                            .stand(Station {
                                call: &call,
                                band: band.as_deref(),
                                mode: mode.as_deref(),
                                ..Station::default()
                            })
                            .await
                        {
                            d.status = Some(standing.status);
                            d.country = standing.country;
                        }
                    }
                }
            }
            {
                let mut decodes = lock(&inner.decodes);
                decodes.push_back((Instant::now(), d.clone()));
                while decodes.len() > KEEP_DECODES {
                    decodes.pop_front();
                }
            }
            inner.bus.publish(ServerEvent::WsjtxDecode(Box::new(d)));
        }
        Message::Clear { .. } => {
            lock(&inner.decodes).clear();
            inner.bus.publish(ServerEvent::WsjtxClear);
        }
        Message::LoggedAdif { adif, .. } => {
            *lock(&inner.last_adif) = Some(Instant::now());
            record(inner, wsjtx::tag_adif_source(&adif)).await;
        }
        Message::QsoLogged(q) => {
            // WSJT-X normally follows this with its own ADIF record, which is richer and
            // spelled the way ADIF wants. Only build one ourselves if it never comes.
            let inner = inner.clone();
            tokio::spawn(async move { fallback(inner, q).await });
        }
        Message::Other(_) => {}
    }
}

/// Whether a decode is someone else calling or answering this station: addressed to the
/// callsign WSJT-X is using (its "My Call"), or else to the station callsign in Settings.
async fn addressed_to_me(inner: &Arc<Inner>, d: &Decode, de_call: Option<&str>) -> bool {
    if d.off_air {
        return false;
    }
    let Some(to) = shackcore::wsjtx::addressee(&d.message) else {
        return false;
    };
    let station = match de_call {
        Some(_) => None,
        None => crate::store::get_station(&inner.db)
            .await
            .ok()
            .flatten()
            .map(|s| s.callsign.trim().to_ascii_uppercase()),
    };
    let me = de_call.map(str::to_owned).or(station);
    let from_me = d
        .heard
        .as_ref()
        .is_some_and(|h| Some(&h.call) == me.as_ref());
    me.is_some_and(|me| !me.is_empty() && me == to) && !from_me
}

async fn fallback(inner: Arc<Inner>, q: QsoLogged) {
    let asked = Instant::now();
    sleep(ADIF_GRACE).await;
    let arrived = lock(&inner.last_adif).is_some_and(|t| t >= asked);
    if !arrived {
        record(&inner, wsjtx::adif_record(&q)).await;
    }
}

/// Adds a logged QSO to the log (completing one already there if it matches) and tells clients.
async fn record(inner: &Arc<Inner>, adif_text: String) {
    let described = adif::parse(adif_text.as_bytes())
        .ok()
        .and_then(|p| p.records.first().and_then(|r| adif::record_to_qso(r).ok()))
        .map(|i| i.data);
    match store::import_adif(&inner.db, adif_text.as_bytes(), ImportOptions::default()).await {
        Ok(report) if report.imported + report.updated > 0 => {
            let call = described.as_ref().and_then(|d| d.callsign.clone());
            // The import has just added or completed it, so it is the callsign's most recently
            // changed QSO.
            let id = match &call {
                Some(call) => sqlx::query_scalar::<_, i64>(
                    "SELECT id FROM qsos WHERE callsign = ? ORDER BY updated_at DESC, id DESC LIMIT 1",
                )
                .bind(call)
                .fetch_optional(&inner.db)
                .await
                .ok()
                .flatten(),
                None => None,
            };
            inner.bus.publish(ServerEvent::QsoLogged(QsoLoggedEvent {
                id,
                callsign: call,
                band: described.as_ref().and_then(|d| d.band.clone()),
                mode: described.as_ref().and_then(|d| d.mode.clone()),
                added: report.imported > 0,
            }));
        }
        Ok(_) => {}
        Err(e) => eprintln!("could not record a QSO from WSJT-X: {e:?}"),
    }
}

fn utc_now() -> String {
    // The time as ISO 8601 UTC, from the system clock.
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let (days, rem) = (secs / 86_400, secs % 86_400);
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem / 60) % 60,
        rem % 60
    )
}
