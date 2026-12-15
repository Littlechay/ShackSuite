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
        highlight: serde_json::from_str(&row.try_get::<String, _>("highlight")?)
            .unwrap_or_default(),
        send_locator: row.try_get::<i64, _>("send_locator")? != 0,
    })
}

async fn put_settings(pool: &SqlitePool, s: &WsjtxSettings) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE wsjtx_settings SET enabled = ?, bind_address = ?, port = ?, highlight = ?, \
         send_locator = ? WHERE id = 1",
    )
    .bind(i64::from(s.enabled))
    .bind(&s.bind_address)
    .bind(i64::from(s.port))
    .bind(serde_json::to_string(&s.highlight).unwrap_or_else(|_| "[]".into()))
    .bind(i64::from(s.send_locator))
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
    /// The settings in force.
    settings: Mutex<WsjtxSettings>,
    /// Callsigns coloured in WSJT-X's Band Activity window: the highlight's key, the
    /// instance, and when the station was last heard.
    highlighted: Mutex<HashMap<String, Highlighted>>,
    /// The station's locator, read from the database at most every half minute.
    station_grid: Mutex<Option<(Instant, String)>>,
    /// The locator last sent to each WSJT-X instance, and when.
    location_sent: Mutex<HashMap<String, (String, Instant)>>,
}

/// A highlight's background and text colours.
type Colours = (wsjtx::Rgb, wsjtx::Rgb);

struct Highlighted {
    key: &'static str,
    id: String,
    heard: Instant,
}

/// A highlight is taken off a station not heard for this long.
const HIGHLIGHT_FOR: Duration = Duration::from_secs(10 * 60);
/// At most this many stations are highlighted at once (WSJT-X asks for about 100).
const MAX_HIGHLIGHTS: usize = 90;
/// A locator WSJT-X doesn't take up is sent again after this long.
const LOCATION_AGAIN: Duration = Duration::from_secs(60);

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

    /// Sends one datagram to a WSJT-X instance, if it is known. Failures only matter to the
    /// next try, so they are ignored.
    async fn send_to(&self, id: &str, datagram: &[u8]) {
        let socket = lock(&self.socket).clone();
        let peer = lock(&self.peers).get(id).copied();
        if let (Some(socket), Some(peer)) = (socket, peer) {
            let _ = socket.send_to(datagram, peer).await;
        }
    }

    /// Colours a heard station in WSJT-X's Band Activity window as the settings ask, changes
    /// its colour when what it would add changes, or takes the colour off.
    async fn highlight_station(&self, id: &str, heard: &wsjtx::Heard) {
        let chosen = lock(&self.settings).highlight.clone();
        let wanted = wsjtx::highlight_for(heard.tier, heard.watch.is_some(), &chosen);
        let mut send: Vec<(String, String, Option<Colours>)> = Vec::new();
        {
            let mut map = lock(&self.highlighted);
            let current = map.get_mut(&heard.call);
            match (wanted, current) {
                (Some((key, ..)), Some(h)) if h.key == key => {
                    h.heard = Instant::now();
                    h.id = id.to_owned();
                }
                (Some((key, bg, fg)), _) => {
                    map.insert(
                        heard.call.clone(),
                        Highlighted {
                            key,
                            id: id.to_owned(),
                            heard: Instant::now(),
                        },
                    );
                    send.push((id.to_owned(), heard.call.clone(), Some((bg, fg))));
                    // Too many: the station heard longest ago loses its colour.
                    while map.len() > MAX_HIGHLIGHTS {
                        let Some(oldest) = map
                            .iter()
                            .min_by_key(|(_, h)| h.heard)
                            .map(|(c, _)| c.clone())
                        else {
                            break;
                        };
                        if let Some(h) = map.remove(&oldest) {
                            send.push((h.id, oldest, None));
                        }
                    }
                }
                (None, Some(_)) => {
                    if let Some(h) = map.remove(&heard.call) {
                        send.push((h.id, heard.call.clone(), None));
                    }
                }
                (None, None) => {}
            }
        }
        for (id, call, colours) in send {
            self.send_to(&id, &wsjtx::highlight(&id, &call, colours))
                .await;
        }
    }

    /// Takes the colour off the highlighted stations that match.
    async fn clear_highlights(&self, which: impl Fn(&Highlighted) -> bool) {
        let gone: Vec<(String, String)> = {
            let mut map = lock(&self.highlighted);
            let calls: Vec<String> = map
                .iter()
                .filter(|(_, h)| which(h))
                .map(|(c, _)| c.clone())
                .collect();
            calls
                .into_iter()
                .filter_map(|c| map.remove(&c).map(|h| (h.id, c)))
                .collect()
        };
        for (id, call) in gone {
            self.send_to(&id, &wsjtx::highlight(&id, &call, None)).await;
        }
    }

    /// Sends WSJT-X the station's locator when it is using another one, for portable and
    /// mobile operating where the station's locator changes. A locator less precise than
    /// WSJT-X's own (`RE78` against `RE78ux`) counts as the same.
    async fn sync_location(&self, status: &WsjtxStatus) {
        if !lock(&self.settings).send_locator {
            return;
        }
        let cached = lock(&self.station_grid)
            .as_ref()
            .filter(|(at, _)| at.elapsed() < Duration::from_secs(30))
            .map(|(_, g)| g.clone());
        let grid = match cached {
            Some(g) => g,
            None => {
                let g = crate::store::get_station(&self.db)
                    .await
                    .ok()
                    .flatten()
                    .and_then(|s| s.grid_square)
                    .unwrap_or_default();
                *lock(&self.station_grid) = Some((Instant::now(), g.clone()));
                g
            }
        };
        // WSJT-X takes four or six characters.
        let Some(grid) = shackcore::history::grid6(&grid) else {
            return;
        };
        let theirs = status.de_grid.trim().to_ascii_uppercase();
        let ours = grid.to_ascii_uppercase();
        if theirs.starts_with(&ours) {
            return;
        }
        {
            let mut sent = lock(&self.location_sent);
            if let Some((g, at)) = sent.get(&status.id)
                && g == &grid
                && at.elapsed() < LOCATION_AGAIN
            {
                return;
            }
            sent.insert(status.id.clone(), (grid.clone(), Instant::now()));
        }
        self.send_to(&status.id, &wsjtx::location(&status.id, &grid))
            .await;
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
            settings: Mutex::default(),
            highlighted: Mutex::default(),
            station_grid: Mutex::default(),
            location_sent: Mutex::default(),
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

    /// Asks every WSJT-X instance heard from to stop transmitting: at once (`Halt Tx`), or
    /// after the current transmission (`after_this_one`, which turns off *Enable Tx*).
    pub async fn halt(&self, after_this_one: bool) -> Result<(), CallError> {
        let socket = lock(&self.inner.socket)
            .clone()
            .ok_or(CallError::NotListening)?;
        if !lock(&self.inner.link).connected() {
            return Err(CallError::NotConnected);
        }
        let peers: Vec<(String, std::net::SocketAddr)> = lock(&self.inner.peers)
            .iter()
            .map(|(id, addr)| (id.clone(), *addr))
            .collect();
        if peers.is_empty() {
            return Err(CallError::NotConnected);
        }
        for (id, peer) in peers {
            socket
                .send_to(&wsjtx::halt_tx(&id, after_this_one), peer)
                .await
                .map_err(|e| CallError::Send(e.to_string()))?;
        }
        Ok(())
    }

    /// Sets WSJT-X's mode and DX call and grid, and has it make up the messages.
    pub async fn configure(&self, c: &wsjtx::WsjtxConfigureRequest) -> Result<(), CallError> {
        self.send_all(|id| wsjtx::configure(id, c)).await
    }

    /// Sends a datagram, built for each instance, to every WSJT-X instance heard from.
    async fn send_all(&self, build: impl Fn(&str) -> Vec<u8>) -> Result<(), CallError> {
        let socket = lock(&self.inner.socket)
            .clone()
            .ok_or(CallError::NotListening)?;
        if !lock(&self.inner.link).connected() {
            return Err(CallError::NotConnected);
        }
        let peers: Vec<(String, SocketAddr)> = lock(&self.inner.peers)
            .iter()
            .map(|(id, addr)| (id.clone(), *addr))
            .collect();
        if peers.is_empty() {
            return Err(CallError::NotConnected);
        }
        for (id, peer) in peers {
            socket
                .send_to(&build(&id), peer)
                .await
                .map_err(|e| CallError::Send(e.to_string()))?;
        }
        Ok(())
    }

    /// Stores new settings and makes the listener use them. Highlights no longer wanted are
    /// taken off at once.
    pub async fn apply(&self, settings: &WsjtxSettings) -> Result<(), sqlx::Error> {
        put_settings(&self.inner.db, settings).await?;
        *lock(&self.inner.settings) = settings.clone();
        self.inner
            .clear_highlights(|h| !settings.highlight.iter().any(|k| k == h.key))
            .await;
        lock(&self.inner.location_sent).clear();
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
        *lock(&inner.settings) = settings.clone();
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
                inner.clear_highlights(|h| h.heard.elapsed() > HIGHLIGHT_FOR).await;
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
            inner.sync_location(&s).await;
            {
                let mut link = lock(&inner.link);
                link.program = Some(s.id.clone());
                link.status = Some(s);
            }
            inner.publish_link();
        }
        Message::Close { ref id } => {
            // A restarted WSJT-X has forgotten the locator and the colours.
            lock(&inner.location_sent).remove(id);
            lock(&inner.highlighted).retain(|_, h| &h.id != id);
            inner.publish_link();
        }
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
                let mut home_grid = None;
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
                    heard.watch = standing.watch;
                    home_grid = standing.home_grid;
                }
                // Its locator if it sent one, else its callbook locator, else its country.
                heard.position = match (&heard.grid, home_grid.as_deref()) {
                    (None, Some(home)) => shackcore::geo::Position::from_callbook(home),
                    _ => None,
                }
                .or(inner
                    .dxcc
                    .position(&heard.call, heard.grid.as_deref())
                    .await
                    .ok()
                    .flatten());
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
            if let Some(heard) = d.heard.as_ref().filter(|_| !d.off_air) {
                inner.highlight_station(&d.id, heard).await;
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
    // The radio, antenna and power in use, where WSJT-X didn't say.
    let adif_text = match store::get_equipment(&inner.db).await {
        Ok(e) if e.is_set() => {
            let band = described
                .as_ref()
                .and_then(|d| d.band.clone())
                .unwrap_or_default();
            e.for_qso(&band).add_to_adif(&adif_text)
        }
        _ => adif_text,
    };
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
