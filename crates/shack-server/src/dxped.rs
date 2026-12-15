//! DXpeditions: the list of operations on the air now, and a live view of where each is being
//! heard (see `shackcore::dxped`).
//!
//! Once switched on (it is off until then), the server:
//!
//! - reads NG3K's announcements every six hours, Club Log's expedition list every 30 minutes
//!   and its Live Streams every ten, keeping the last copy of each in the database so a
//!   restart without the internet still knows who is out there;
//! - works out which calls are on now and follows them;
//! - records every report of a followed call: cluster spots and this station's WSJT-X decodes
//!   from the event bus, PSK Reporter reports (one MQTT connection to `mqtt.pskreporter.info`,
//!   subscribed to each followed call's signal only), and the Reverse Beacon Network's CW/RTTY
//!   (port 7000) and FT8 (port 7001) skimmer feeds, which are read and filtered here because
//!   the RBN's relays have no filtering;
//! - tells clients when anything changed (`dxped_changed`, at most every five seconds), so they
//!   ask again for their own window.
//!
//! Network connections are made only while something is followed. Reports are kept in memory
//! for three hours.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use rumqttc::{AsyncClient, Event, MqttOptions, Packet, QoS};
use shackcore::dxcc::DxccTable;
use shackcore::dxped::{
    self, ActivityQuery, ActivityRow, ActivityStore, Announced, BandForecast, CREDIT,
    ClublogExpedition, DxpedSettings, DxpedStatus, Dxpedition, GreylineHint, HourChance,
    Livestream, ManualEntry, Sighting, SightingSource, SourceStatus, followed_call, mode_key,
};
use shackcore::geo::{Position, locator_centre};
use shackcore::ionosphere::predict::{LatLon, Mode, PathForecast};
use shackcore::ionosphere::{bearing, distance_km};
use shackcore::propagation::snr_in_comment;
use shackcore::pskreporter::{iso_utc, parse_report, topic_for_sender};
use shackcore::spot::{band_for_khz, parse_spot_line};
use shackcore::telnet::{TelnetFilter, looks_like_login_prompt};
use sqlx::{Row, SqlitePool};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::{Notify, broadcast};
use tokio::time::{sleep, timeout};

use crate::dxcc::Dxcc;
use crate::events::{EventBus, ServerEvent};
use crate::forecast::Forecast;
use crate::store;

const NG3K_EVERY: i64 = 6 * 3600;
const CLUBLOG_EVERY: i64 = 30 * 60;
const LIVESTREAMS_EVERY: i64 = 10 * 60;
/// After a failed fetch, try again after this long.
const FETCH_RETRY: i64 = 15 * 60;
/// Forecasts are kept this long (seconds), as the model's maps are.
const FORECAST_KEEP: i64 = 600;
const RBN_HOST: &str = "telnet.reversebeacon.net";
const FIRST_RETRY: Duration = Duration::from_secs(5);
const LONGEST_RETRY: Duration = Duration::from_secs(300);
const MAX_LINE: usize = 4096;

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The settings, from the database.
pub async fn get_settings(pool: &SqlitePool) -> Result<DxpedSettings, sqlx::Error> {
    let row = sqlx::query(
        "SELECT enabled, ng3k, clublog, pskreporter, rbn FROM dxped_settings WHERE id = 1",
    )
    .fetch_one(pool)
    .await?;
    let on = |name: &str| -> Result<bool, sqlx::Error> { Ok(row.try_get::<i64, _>(name)? != 0) };
    Ok(DxpedSettings {
        enabled: on("enabled")?,
        ng3k: on("ng3k")?,
        clublog: on("clublog")?,
        pskreporter: on("pskreporter")?,
        rbn: on("rbn")?,
    })
}

async fn get_manual(pool: &SqlitePool) -> Result<Vec<ManualEntry>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT call, entity, start_date, end_date, note, hidden FROM dxped_manual ORDER BY call",
    )
    .fetch_all(pool)
    .await?;
    rows.iter()
        .map(|r| {
            Ok(ManualEntry {
                call: r.try_get("call")?,
                entity: r.try_get("entity")?,
                start: r.try_get("start_date")?,
                end: r.try_get("end_date")?,
                note: r.try_get("note")?,
                hidden: r.try_get::<i64, _>("hidden")? != 0,
            })
        })
        .collect()
}

/// What a client asks for: the activity in its window, and the calls followed but not heard
/// in it.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct DxpedActivity {
    /// The window (minutes).
    pub minutes: u32,
    /// When this was put together (ISO 8601 UTC).
    pub time: String,
    pub rows: Vec<ActivityRow>,
    /// Followed calls with no report in the window, and when each was last heard (if in the
    /// last three hours).
    pub quiet: Vec<QuietCall>,
    /// Set when the station has no grid square, so neither forecasts nor distances can be
    /// given.
    pub no_station: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct QuietCall {
    pub call: String,
    pub entity: Option<String>,
    pub last_heard: Option<String>,
}

/// The DXpedition module. Cheap to clone.
#[derive(Clone)]
pub struct Dxpeditions {
    inner: Arc<Inner>,
}

#[derive(Default)]
struct Sources {
    announced: Vec<Announced>,
    clublog: Vec<ClublogExpedition>,
    livestreams: Vec<Livestream>,
    manual: Vec<ManualEntry>,
    /// When each was last fetched or tried (Unix seconds), and whether it worked.
    fetched: HashMap<&'static str, (i64, bool)>,
}

struct Inner {
    db: SqlitePool,
    bus: EventBus,
    dxcc: Dxcc,
    forecast: Forecast,
    broker: (String, u16),
    /// Made the first time a list is fetched, so a server with the module off makes none.
    http: std::sync::OnceLock<Option<reqwest::Client>>,
    settings: Mutex<DxpedSettings>,
    sources: Mutex<Sources>,
    directory: Mutex<Arc<Vec<Dxpedition>>>,
    followed: Mutex<HashSet<String>>,
    store: Mutex<ActivityStore>,
    status: Mutex<BTreeMap<String, SourceStatus>>,
    /// Report times by source, for the rate shown.
    arrivals: Mutex<HashMap<String, VecDeque<i64>>>,
    forecasts: Mutex<HashMap<String, (i64, Arc<PathForecast>)>>,
    /// The settings changed: fetch again, reconnect.
    settings_changed: Notify,
    /// The followed calls changed: resubscribe.
    follow_changed: Notify,
    /// Something new was recorded since clients were last told.
    dirty: AtomicBool,
}

impl Dxpeditions {
    /// Starts the module's tasks. Needs a running Tokio runtime.
    pub fn start(db: SqlitePool, bus: EventBus, dxcc: Dxcc, forecast: Forecast) -> Self {
        let broker = std::env::var("SHACK_PSKR_MQTT")
            .unwrap_or_else(|_| shackcore::pskreporter::DEFAULT_BROKER.into());
        let inner = Arc::new(Inner {
            db,
            bus: bus.clone(),
            dxcc,
            forecast,
            broker: crate::pskreporter::broker_address(&broker),
            http: std::sync::OnceLock::new(),
            settings: Mutex::new(DxpedSettings::default()),
            sources: Mutex::new(Sources::default()),
            directory: Mutex::new(Arc::new(vec![])),
            followed: Mutex::new(HashSet::new()),
            store: Mutex::new(ActivityStore::default()),
            status: Mutex::new(BTreeMap::new()),
            arrivals: Mutex::new(HashMap::new()),
            forecasts: Mutex::new(HashMap::new()),
            settings_changed: Notify::new(),
            follow_changed: Notify::new(),
            dirty: AtomicBool::new(false),
        });
        // Listening before anything else starts, so no early event is missed.
        tokio::spawn(listen(inner.clone(), bus.subscribe()));
        tokio::spawn(directory_loop(inner.clone()));
        tokio::spawn(psk_loop(inner.clone()));
        tokio::spawn(rbn_loop(inner.clone(), 7000, "rbn_cw"));
        tokio::spawn(rbn_loop(inner.clone(), 7001, "rbn_ft8"));
        tokio::spawn(tick(inner.clone()));
        Self { inner }
    }

    pub async fn settings(&self) -> Result<DxpedSettings, sqlx::Error> {
        get_settings(&self.inner.db).await
    }

    pub async fn put_settings(&self, s: DxpedSettings) -> Result<DxpedSettings, sqlx::Error> {
        sqlx::query(
            "UPDATE dxped_settings SET enabled = ?, ng3k = ?, clublog = ?, pskreporter = ?, \
             rbn = ? WHERE id = 1",
        )
        .bind(i64::from(s.enabled))
        .bind(i64::from(s.ng3k))
        .bind(i64::from(s.clublog))
        .bind(i64::from(s.pskreporter))
        .bind(i64::from(s.rbn))
        .execute(&self.inner.db)
        .await?;
        let saved = get_settings(&self.inner.db).await?;
        *lock(&self.inner.settings) = saved.clone();
        self.inner.rebuild().await;
        self.inner.settings_changed.notify_waiters();
        self.inner.follow_changed.notify_waiters();
        Ok(saved)
    }

    /// Adds a call by hand, or changes or hides one.
    pub async fn put_manual(&self, e: ManualEntry) -> Result<ManualEntry, sqlx::Error> {
        let call = dxped::normalise_call(&e.call);
        let clean = |s: &Option<String>| {
            s.as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        };
        sqlx::query(
            "INSERT INTO dxped_manual (call, entity, start_date, end_date, note, hidden) \
             VALUES (?, ?, ?, ?, ?, ?) ON CONFLICT(call) DO UPDATE SET entity = excluded.entity, \
             start_date = excluded.start_date, end_date = excluded.end_date, \
             note = excluded.note, hidden = excluded.hidden, \
             updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')",
        )
        .bind(&call)
        .bind(clean(&e.entity))
        .bind(clean(&e.start))
        .bind(clean(&e.end))
        .bind(clean(&e.note))
        .bind(i64::from(e.hidden))
        .execute(&self.inner.db)
        .await?;
        self.inner.reload_manual().await?;
        Ok(ManualEntry {
            call,
            entity: clean(&e.entity),
            start: clean(&e.start),
            end: clean(&e.end),
            note: clean(&e.note),
            hidden: e.hidden,
        })
    }

    /// Removes a call added or hidden by hand. Returns whether there was one.
    pub async fn delete_manual(&self, call: &str) -> Result<bool, sqlx::Error> {
        let done = sqlx::query("DELETE FROM dxped_manual WHERE call = ?")
            .bind(dxped::normalise_call(call))
            .execute(&self.inner.db)
            .await?;
        self.inner.reload_manual().await?;
        Ok(done.rows_affected() > 0)
    }

    pub fn directory(&self) -> Arc<Vec<Dxpedition>> {
        lock(&self.inner.directory).clone()
    }

    pub async fn status(&self) -> DxpedStatus {
        let settings = lock(&self.inner.settings).clone();
        let now = now_unix();
        let mut sources: Vec<SourceStatus> = lock(&self.inner.status).values().cloned().collect();
        // The sources on the event bus have no connection of their own: they are listened to
        // whenever the module is on.
        for (name, msg) in [
            ("cluster", "spots from the DX Cluster tab's connection"),
            ("wsjtx", "decodes from WSJT-X or WS, when running"),
        ] {
            sources.push(SourceStatus {
                source: name.into(),
                state: if settings.enabled { "listening" } else { "off" }.into(),
                message: Some(msg.into()),
                last: None,
                reports_last_hour: 0,
            });
        }
        let arrivals = lock(&self.inner.arrivals);
        for s in &mut sources {
            s.reports_last_hour = arrivals
                .get(&s.source)
                .map_or(0, |q| q.iter().filter(|&&t| now - t <= 3600).count() as u32);
        }
        let mut followed: Vec<String> = lock(&self.inner.followed).iter().cloned().collect();
        followed.sort();
        DxpedStatus {
            settings,
            sources,
            followed,
            credit: CREDIT.into(),
        }
    }

    /// Fetches the lists again now.
    pub fn refresh(&self) {
        lock(&self.inner.sources).fetched.clear();
        self.inner.settings_changed.notify_waiters();
    }

    /// The activity within a window, with a forecast for each row.
    pub async fn activity(&self, q: &ActivityQuery) -> DxpedActivity {
        let now = now_unix();
        let station = self.inner.forecast.station().await.ok();
        let home = station.map(|s| (s.lat, s.lon));
        let mut rows = {
            let store = lock(&self.inner.store);
            dxped::summarise(&store, q, home, now)
        };
        let table = self.inner.dxcc.table().await.ok().flatten();
        if let Some(station) = station {
            for row in &mut rows {
                row.forecast = self
                    .inner
                    .band_forecast(row, station, table.as_deref())
                    .await;
            }
        }
        let heard: HashSet<&str> = rows.iter().map(|r| r.call.as_str()).collect();
        let last = lock(&self.inner.store).last_heard();
        let directory = self.directory();
        let mut quiet: Vec<QuietCall> = directory
            .iter()
            .filter(|d| d.followed && !heard.contains(d.call.as_str()))
            .filter(|d| {
                q.call
                    .as_deref()
                    .is_none_or(|c| dxped::normalise_call(c) == d.call)
            })
            .map(|d| QuietCall {
                call: d.call.clone(),
                entity: d.entity.clone(),
                last_heard: last.get(&d.call).map(|&t| iso_utc(t)),
            })
            .collect();
        quiet.sort_by(|a, b| b.last_heard.cmp(&a.last_heard).then(a.call.cmp(&b.call)));
        DxpedActivity {
            minutes: q.minutes,
            time: iso_utc(now),
            rows,
            quiet,
            no_station: station.is_none(),
        }
    }
}

impl Inner {
    fn set_status(&self, source: &str, state: &str, message: Option<String>, last: Option<i64>) {
        let mut all = lock(&self.status);
        let s = all
            .entry(source.to_owned())
            .or_insert_with(|| SourceStatus {
                source: source.to_owned(),
                ..Default::default()
            });
        s.state = state.to_owned();
        s.message = message;
        if let Some(t) = last {
            s.last = Some(iso_utc(t));
        }
    }

    async fn reload_manual(&self) -> Result<(), sqlx::Error> {
        let manual = get_manual(&self.db).await?;
        lock(&self.sources).manual = manual;
        self.rebuild().await;
        Ok(())
    }

    /// Works out the directory and the followed calls again.
    async fn rebuild(&self) {
        let enabled = lock(&self.settings).enabled;
        let mut directory = {
            let s = lock(&self.sources);
            dxped::build_directory(
                &s.announced,
                &s.clublog,
                &s.livestreams,
                &s.manual,
                now_unix(),
            )
        };
        if !enabled {
            for d in &mut directory {
                d.followed = false;
            }
        }
        let followed: HashSet<String> = if enabled {
            directory
                .iter()
                .filter(|d| d.followed)
                .map(|d| d.call.clone())
                .collect()
        } else {
            HashSet::new()
        };
        *lock(&self.directory) = Arc::new(directory);
        let changed = {
            let mut f = lock(&self.followed);
            let changed = *f != followed;
            *f = followed;
            changed
        };
        if changed {
            self.follow_changed.notify_waiters();
        }
        self.dirty.store(true, Ordering::Relaxed);
    }

    fn followed(&self) -> HashSet<String> {
        lock(&self.followed).clone()
    }

    fn record(&self, s: Sighting) {
        self.record_via(s, None);
    }

    /// Records a sighting; `via` names the connection it came in on, for its report rate.
    fn record_via(&self, s: Sighting, via: Option<&str>) {
        let key = via.unwrap_or(match s.source {
            SightingSource::Local => "wsjtx",
            SightingSource::Cluster => "cluster",
            SightingSource::Rbn => "rbn",
            SightingSource::Pskreporter => "pskreporter",
        });
        let mut arrivals = lock(&self.arrivals);
        let q = arrivals.entry(key.to_owned()).or_default();
        q.push_back(s.unix);
        while q.len() > 50_000 {
            q.pop_front();
        }
        drop(arrivals);
        lock(&self.store).add(s);
        self.dirty.store(true, Ordering::Relaxed);
    }

    /// The model's forecast for a row's band, from the DXpedition to the station.
    async fn band_forecast(
        &self,
        row: &ActivityRow,
        station: LatLon,
        table: Option<&DxccTable>,
    ) -> Option<BandForecast> {
        // Only the bands the model knows (160 m to 6 m).
        shackcore::ionosphere::predict::band_mhz(&row.band)?;
        let (dx, placed_by) = match row.dx_grid.as_deref().and_then(locator_centre) {
            Some((lat, lon)) => (LatLon { lat, lon }, "grid"),
            None => {
                let e = table?.lookup(&row.call)?;
                (
                    LatLon {
                        lat: e.lat,
                        lon: e.lon,
                    },
                    "entity",
                )
            }
        };
        let mode = dxped::forecast_mode(row.mode.as_deref());
        let pf = self.path_forecast(&row.call, dx, station, mode).await?;
        let now = now_unix();
        let chance = |o: &shackcore::ionosphere::predict::PathOutlook| {
            o.bands
                .iter()
                .find(|b| b.band == row.band)
                .map(|b| (b.reliability, b.snr))
        };
        let (reliability, snr) = chance(&pf.now)?;
        let hour0 = now - now.rem_euclid(3600);
        let by_hour = |k: i64| -> Option<HourChance> {
            let t = hour0 + k * 3600;
            let h = (t.rem_euclid(86_400) / 3600) as usize;
            let o = pf.hours.get(h)?;
            Some(HourChance {
                time: iso_utc(t),
                reliability: chance(o)?.0,
            })
        };
        let next_hours: Vec<HourChance> = (1..=6).filter_map(by_hour).collect();
        let best_hour = (1..=24)
            .filter_map(by_hour)
            .max_by(|a, b| a.reliability.cmp(&b.reliability).then(b.time.cmp(&a.time)));
        let greyline = pf
            .greyline
            .iter()
            .find(|w| w.band == row.band)
            .map(|w| GreylineHint {
                start: w.start.clone(),
                end: w.end.clone(),
                reliability: w.reliability,
                reliability_without: w.reliability_without,
            });
        let home = (station.lat, station.lon);
        let there = (dx.lat, dx.lon);
        Some(BandForecast {
            mode,
            reliability,
            snr: snr.map(|s| (s * 10.0).round() / 10.0),
            muf: (pf.now.muf * 10.0).round() / 10.0,
            next_hours,
            best_hour,
            greyline,
            distance_km: distance_km(home, there).round(),
            bearing: bearing(home, there).round(),
            placed_by: placed_by.into(),
        })
    }

    async fn path_forecast(
        &self,
        call: &str,
        dx: LatLon,
        station: LatLon,
        mode: Mode,
    ) -> Option<Arc<PathForecast>> {
        let now = now_unix();
        let key = format!(
            "{call}/{mode:?}/{:.1}/{:.1}/{:.1}/{:.1}",
            dx.lat, dx.lon, station.lat, station.lon
        );
        if let Some((at, f)) = lock(&self.forecasts).get(&key)
            && now - at < FORECAST_KEEP
        {
            return Some(f.clone());
        }
        // From the DXpedition to here: the noise that matters is this station's.
        let f = Arc::new(
            self.forecast
                .path(Some(dx), station, mode, None)
                .await
                .ok()?,
        );
        let mut cache = lock(&self.forecasts);
        cache.retain(|_, (at, _)| now - *at < FORECAST_KEEP);
        cache.insert(key, (now, f.clone()));
        Some(f)
    }

    /// A hearer's position and continent: its locator if given, else its DXCC entity.
    fn place(
        table: Option<&DxccTable>,
        call: &str,
        grid: Option<&str>,
    ) -> (Option<(f64, f64)>, Option<String>) {
        let base = base_call(call);
        let entity = table.and_then(|t| t.lookup(base));
        let at = Position::best(grid, entity).map(|p| (p.lat, p.lon));
        (at, entity.map(|e| e.continent.clone()))
    }
}

/// The callsign a spotter or receiver goes by: no `-#` or SSID, and the part of a `/` form
/// holding a digit.
fn base_call(call: &str) -> &str {
    let call = call.split('-').next().unwrap_or(call);
    call.split('/')
        .filter(|p| p.chars().any(|c| c.is_ascii_digit()))
        .max_by_key(|p| p.len())
        .unwrap_or(call)
}

/// Whether a spot comment says nothing but the mode and a report (`FT8 -15 dB`), which the
/// row already shows.
fn only_mode_and_report(comment: &str) -> bool {
    comment.split_whitespace().all(|w| {
        let w = w.to_ascii_uppercase();
        mode_key(&w).is_some_and(|m| ["CW", "SSB", "FT8", "FT4", "RTTY"].contains(&m.as_str()))
            || w == "DB"
            || w.trim_end_matches("DB").parse::<i32>().is_ok()
    })
}

/// The mode a skimmer or spot comment names first (`CW 24 dB 28 WPM CQ`).
fn mode_in_comment(comment: &str) -> Option<String> {
    comment
        .split_whitespace()
        .take(2)
        .find_map(|w| match w.to_ascii_uppercase().as_str() {
            "CW" | "RTTY" | "FT8" | "FT4" | "SSB" | "USB" | "LSB" => mode_key(w),
            _ => None,
        })
}

// ---------------------------------------------------------------------------------------------
// The directory

async fn fetch_text(inner: &Inner, url: &str) -> Result<String, String> {
    let http = inner
        .http
        .get_or_init(|| {
            reqwest::Client::builder()
                .user_agent(concat!(
                    "ShackSuite/",
                    env!("CARGO_PKG_VERSION"),
                    " (+https://github.com/littlechay/rustlogger)"
                ))
                .timeout(Duration::from_secs(30))
                .build()
                .ok()
        })
        .as_ref()
        .ok_or("no HTTP client")?;
    http.get(url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|e| e.to_string())?
        .text()
        .await
        .map_err(|e| e.to_string())
}

async fn save_cache(db: &SqlitePool, source: &str, body: &str, at: i64) {
    let r = sqlx::query(
        "INSERT INTO dxped_cache (source, body, fetched_at) VALUES (?, ?, ?) \
         ON CONFLICT(source) DO UPDATE SET body = excluded.body, fetched_at = excluded.fetched_at",
    )
    .bind(source)
    .bind(body)
    .bind(at)
    .execute(db)
    .await;
    if let Err(e) = r {
        eprintln!("DXpeditions: could not keep the {source} list: {e}");
    }
}

/// Reads one list into `sources`. Returns an error message for the status.
fn apply(sources: &mut Sources, which: &str, body: &str) -> Result<usize, String> {
    match which {
        "ng3k" => {
            let a = dxped::parse_ng3k_rss(body);
            if a.is_empty() {
                return Err("no operations in NG3K's feed".into());
            }
            let n = a.len();
            sources.announced = a;
            Ok(n)
        }
        "clublog" => {
            let c = dxped::parse_clublog_expeditions(body)?;
            let n = c.len();
            sources.clublog = c;
            Ok(n)
        }
        "livestreams" => {
            let l = dxped::parse_clublog_livestreams(body)?;
            let n = l.len();
            sources.livestreams = l;
            Ok(n)
        }
        _ => Err("unknown list".into()),
    }
}

async fn directory_loop(inner: Arc<Inner>) {
    match get_settings(&inner.db).await {
        Ok(s) => *lock(&inner.settings) = s,
        Err(e) => eprintln!("DXpeditions: could not read the settings: {e}"),
    }
    if let Err(e) = inner.reload_manual().await {
        eprintln!("DXpeditions: could not read the calls added by hand: {e}");
    }
    // The last copies, so a restart without the internet still knows who is out there.
    if let Ok(rows) = sqlx::query("SELECT source, body, fetched_at FROM dxped_cache")
        .fetch_all(&inner.db)
        .await
    {
        let mut sources = lock(&inner.sources);
        for r in rows {
            let (Ok(source), Ok(body), Ok(at)) = (
                r.try_get::<String, _>("source"),
                r.try_get::<String, _>("body"),
                r.try_get::<i64, _>("fetched_at"),
            ) else {
                continue;
            };
            if apply(&mut sources, &source, &body).is_ok() {
                let key: &'static str = match source.as_str() {
                    "ng3k" => "ng3k",
                    "clublog" => "clublog",
                    _ => "livestreams",
                };
                sources.fetched.insert(key, (at, true));
            }
        }
    }
    inner.rebuild().await;

    loop {
        let settings = lock(&inner.settings).clone();
        let lists: [(&'static str, &str, i64, bool); 3] = [
            ("ng3k", dxped::NG3K_RSS_URL, NG3K_EVERY, settings.ng3k),
            (
                "clublog",
                dxped::CLUBLOG_EXPEDITIONS_URL,
                CLUBLOG_EVERY,
                settings.clublog,
            ),
            (
                "livestreams",
                dxped::CLUBLOG_LIVESTREAMS_URL,
                LIVESTREAMS_EVERY,
                settings.clublog,
            ),
        ];
        for (which, default_url, every, wanted) in lists {
            if !settings.enabled || !wanted {
                inner.set_status(which, "off", None, None);
                continue;
            }
            let now = now_unix();
            let due = match lock(&inner.sources).fetched.get(which) {
                Some(&(at, true)) => now - at >= every,
                Some(&(at, false)) => now - at >= FETCH_RETRY,
                None => true,
            };
            if !due {
                continue;
            }
            let env = format!("SHACK_DXPED_{}_URL", which.to_ascii_uppercase());
            let url = std::env::var(env).unwrap_or_else(|_| default_url.into());
            let result = fetch_text(&inner, &url).await;
            let now = now_unix();
            match result {
                Ok(body) => {
                    let applied = apply(&mut lock(&inner.sources), which, &body);
                    match applied {
                        Ok(n) => {
                            lock(&inner.sources).fetched.insert(which, (now, true));
                            save_cache(&inner.db, which, &body, now).await;
                            inner.set_status(which, "ok", Some(format!("{n} listed")), Some(now));
                        }
                        Err(e) => {
                            lock(&inner.sources).fetched.insert(which, (now, false));
                            inner.set_status(which, "error", Some(e), None);
                        }
                    }
                }
                Err(e) => {
                    lock(&inner.sources).fetched.insert(which, (now, false));
                    inner.set_status(which, "error", Some(e), None);
                }
            }
        }
        // Dates roll over and Club Log activity ages, so work it out again every minute.
        inner.rebuild().await;
        tokio::select! {
            () = sleep(Duration::from_secs(60)) => {}
            () = inner.settings_changed.notified() => {}
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The event bus: cluster spots and this station's decodes

#[derive(Default)]
struct Context {
    dial_hz: Option<u64>,
    wsjtx_mode: Option<String>,
}

async fn listen(inner: Arc<Inner>, mut events: broadcast::Receiver<ServerEvent>) {
    let mut ctx = Context::default();
    loop {
        let event = match events.recv().await {
            Ok(e) => e,
            Err(broadcast::error::RecvError::Lagged(_)) => continue,
            Err(broadcast::error::RecvError::Closed) => return,
        };
        match event {
            ServerEvent::WsjtxStatus(link) => {
                if let Some(s) = &link.status {
                    ctx.dial_hz = Some(s.dial_freq_hz).filter(|f| *f > 0);
                    ctx.wsjtx_mode = mode_key(&s.mode);
                }
            }
            ServerEvent::Spot(spot) => {
                let followed = inner.followed();
                let Some(call) = followed_call(&spot.dx_call, &followed).cloned() else {
                    continue;
                };
                let Some(band) = spot.band.clone() else {
                    continue;
                };
                let spotter = spot.spotter.clone().unwrap_or_default();
                let table = inner.dxcc.table().await.ok().flatten();
                let (heard_at, continent) =
                    Inner::place(table.as_deref(), &spotter, spot.spotter_grid.as_deref());
                let comment = spot
                    .comment
                    .clone()
                    .filter(|c| !c.trim().is_empty() && !only_mode_and_report(c));
                let mode = spot
                    .mode
                    .as_deref()
                    .and_then(mode_key)
                    .or_else(|| spot.comment.as_deref().and_then(mode_in_comment));
                let snr = spot.comment.as_deref().and_then(snr_in_comment);
                let now = now_unix();
                let unix = dxped::parse_utc(&spot.spot_time).unwrap_or(now).min(now);
                let skimmer = spotter.ends_with("-#");
                inner.record(Sighting {
                    call,
                    reported_as: dxped::normalise_call(&spot.dx_call),
                    band,
                    mode,
                    freq_khz: Some(spot.freq_khz),
                    unix,
                    source: if skimmer {
                        SightingSource::Rbn
                    } else {
                        SightingSource::Cluster
                    },
                    heard_by: Some(base_call(&spotter).to_owned()).filter(|s| !s.is_empty()),
                    heard_at,
                    continent,
                    snr,
                    dx_grid: None,
                    comment: if skimmer { None } else { comment },
                });
            }
            ServerEvent::WsjtxDecode(decode) => {
                if decode.off_air {
                    continue;
                }
                let followed = inner.followed();
                if followed.is_empty() {
                    continue;
                }
                // Fox and Hound and SuperFox messages don't always parse as a standard
                // exchange, so look at every word: `K1ABC RR73; W9XYZ <VP8TAA> -12`.
                let heard_call = decode.heard.as_ref().map(|h| h.call.clone());
                let found = heard_call
                    .iter()
                    .chain(decode.cq_call.iter())
                    .find_map(|c| followed_call(c, &followed).cloned())
                    .or_else(|| {
                        decode.message.split_whitespace().find_map(|w| {
                            let w = w.trim_matches(|c: char| c == '<' || c == '>' || c == ';');
                            followed_call(w, &followed).cloned()
                        })
                    });
                let Some(call) = found else { continue };
                let freq_hz = ctx.dial_hz.map(|d| d + u64::from(decode.df));
                let Some(band) = freq_hz.and_then(|hz| band_for_khz(hz as f64 / 1000.0)) else {
                    continue;
                };
                let grid = decode
                    .heard
                    .as_ref()
                    .filter(|h| followed_call(&h.call, &followed).is_some())
                    .and_then(|h| h.grid.clone());
                inner.record(Sighting {
                    call: call.clone(),
                    reported_as: call,
                    band: band.to_owned(),
                    mode: mode_key(&decode.mode).or(ctx.wsjtx_mode.clone()),
                    freq_khz: freq_hz.map(|hz| hz as f64 / 1000.0),
                    unix: now_unix(),
                    source: SightingSource::Local,
                    heard_by: None,
                    heard_at: None,
                    continent: None,
                    snr: Some(decode.snr),
                    dx_grid: grid,
                    comment: None,
                });
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------------------------
// PSK Reporter

async fn psk_loop(inner: Arc<Inner>) {
    let mut wait = FIRST_RETRY;
    loop {
        let settings = lock(&inner.settings).clone();
        let mut calls: Vec<String> = inner.followed().into_iter().collect();
        calls.sort();
        if !settings.enabled || !settings.pskreporter {
            inner.set_status("pskreporter", "off", None, None);
            inner.follow_changed.notified().await;
            continue;
        }
        if calls.is_empty() {
            inner.set_status(
                "pskreporter",
                "waiting",
                Some("nothing followed".into()),
                None,
            );
            inner.follow_changed.notified().await;
            continue;
        }
        inner.set_status("pskreporter", "connecting", None, None);
        let outcome = tokio::select! {
            o = psk_follow(&inner, &calls) => Some(o),
            () = inner.follow_changed.notified() => None,
        };
        match outcome {
            None => wait = FIRST_RETRY,
            Some((connected, error)) => {
                if connected {
                    wait = FIRST_RETRY;
                }
                inner.set_status("pskreporter", "retrying", Some(error), None);
                tokio::select! {
                    () = sleep(wait) => {}
                    () = inner.follow_changed.notified() => wait = FIRST_RETRY,
                }
                wait = (wait * 2).min(LONGEST_RETRY);
            }
        }
    }
}

async fn psk_follow(inner: &Arc<Inner>, calls: &[String]) -> (bool, String) {
    let suffix = (now_unix() as u64 ^ u64::from(std::process::id()).rotate_left(7)) % 0xffff;
    let mut options = MqttOptions::new(
        format!("ShackSuite-dxped-{suffix:04x}"),
        inner.broker.0.clone(),
        inner.broker.1,
    );
    options.set_keep_alive(Duration::from_secs(60));
    options.set_clean_session(true);
    options.set_max_packet_size(64 * 1024, 64 * 1024);
    let (client, mut events) = AsyncClient::new(options, 64);
    let mut connected = false;
    loop {
        match events.poll().await {
            Ok(Event::Incoming(Packet::ConnAck(_))) => {
                connected = true;
                for call in calls {
                    if let Err(e) = client
                        .subscribe(topic_for_sender(call), QoS::AtMostOnce)
                        .await
                    {
                        return (connected, format!("could not subscribe: {e}"));
                    }
                }
            }
            Ok(Event::Incoming(Packet::SubAck(_))) => {
                inner.set_status(
                    "pskreporter",
                    "connected",
                    Some(format!("following {} calls", calls.len())),
                    None,
                );
            }
            Ok(Event::Incoming(Packet::Publish(p))) => {
                let Ok(r) = parse_report(&p.payload) else {
                    continue;
                };
                let followed = inner.followed();
                let Some(call) = followed_call(&r.sender, &followed).cloned() else {
                    continue;
                };
                let Some(band) = r.band.clone() else { continue };
                let table = inner.dxcc.table().await.ok().flatten();
                let (heard_at, continent) =
                    Inner::place(table.as_deref(), &r.receiver, r.receiver_grid.as_deref());
                let now = now_unix();
                inner.set_status("pskreporter", "connected", None, Some(now));
                inner.record(Sighting {
                    call,
                    reported_as: r.sender.clone(),
                    band,
                    mode: r.mode.as_deref().and_then(mode_key),
                    freq_khz: r.frequency_hz.map(|hz| hz as f64 / 1000.0),
                    unix: r.unix.min(now),
                    source: SightingSource::Pskreporter,
                    heard_by: Some(base_call(&r.receiver).to_owned()),
                    heard_at,
                    continent,
                    snr: r.snr,
                    dx_grid: r.sender_grid.clone(),
                    comment: None,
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

// ---------------------------------------------------------------------------------------------
// Reverse Beacon Network

async fn rbn_loop(inner: Arc<Inner>, port: u16, name: &'static str) {
    let host = std::env::var("SHACK_RBN_HOST").unwrap_or_else(|_| RBN_HOST.into());
    let mut wait = FIRST_RETRY;
    loop {
        let settings = lock(&inner.settings).clone();
        if !settings.enabled || !settings.rbn {
            inner.set_status(name, "off", None, None);
            inner.settings_changed.notified().await;
            continue;
        }
        if inner.followed().is_empty() {
            inner.set_status(name, "waiting", Some("nothing followed".into()), None);
            tokio::select! {
                () = inner.follow_changed.notified() => {}
                () = inner.settings_changed.notified() => {}
            }
            continue;
        }
        let login = match store::get_station(&inner.db).await {
            Ok(Some(s)) if !s.callsign.trim().is_empty() => s.callsign.trim().to_ascii_uppercase(),
            _ => {
                inner.set_status(
                    name,
                    "waiting",
                    Some("the RBN needs the station callsign to log in".into()),
                    None,
                );
                tokio::select! {
                    () = sleep(Duration::from_secs(120)) => {}
                    () = inner.settings_changed.notified() => {}
                }
                continue;
            }
        };
        inner.set_status(name, "connecting", None, None);
        let outcome = tokio::select! {
            o = rbn_session(&inner, &host, port, name, &login) => Some(o),
            () = inner.settings_changed.notified() => None,
        };
        match outcome {
            None => wait = FIRST_RETRY,
            Some((connected, error)) => {
                if connected {
                    wait = FIRST_RETRY;
                }
                inner.set_status(name, "retrying", Some(error), None);
                tokio::select! {
                    () = sleep(wait) => {}
                    () = inner.settings_changed.notified() => wait = FIRST_RETRY,
                }
                wait = (wait * 2).min(LONGEST_RETRY);
            }
        }
    }
}

async fn rbn_session(
    inner: &Arc<Inner>,
    host: &str,
    port: u16,
    name: &str,
    login: &str,
) -> (bool, String) {
    let stream = match timeout(Duration::from_secs(15), TcpStream::connect((host, port))).await {
        Ok(Ok(s)) => s,
        Ok(Err(e)) => return (false, format!("{host}:{port}: {e}")),
        Err(_) => return (false, format!("{host}:{port}: no answer")),
    };
    let (mut rd, mut wr) = stream.into_split();
    let mut filter = TelnetFilter::new();
    let mut line: Vec<u8> = Vec::new();
    let mut buf = [0u8; 8192];
    let mut logged_in = false;
    let login_by = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let read = if logged_in {
            // The feed is never quiet for long; a silent one is dead.
            timeout(Duration::from_secs(180), rd.read(&mut buf)).await
        } else {
            match tokio::time::timeout_at(login_by, rd.read(&mut buf)).await {
                Ok(r) => Ok(r),
                Err(_) => {
                    // No prompt seen: log in anyway.
                    if let Err(e) = wr.write_all(format!("{login}\r\n").as_bytes()).await {
                        return (false, e.to_string());
                    }
                    logged_in = true;
                    inner.set_status(name, "connected", None, None);
                    continue;
                }
            }
        };
        let n = match read {
            Ok(Ok(0)) => return (logged_in, "the RBN closed the connection".into()),
            Ok(Ok(n)) => n,
            Ok(Err(e)) => return (logged_in, e.to_string()),
            Err(_) => return (logged_in, "no data for three minutes".into()),
        };
        let (data, reply) = filter.feed(&buf[..n]);
        if !reply.is_empty() {
            let _ = wr.write_all(&reply).await;
        }
        for &b in &data {
            if b == b'\n' {
                let text = String::from_utf8_lossy(&line).trim().to_owned();
                line.clear();
                if !text.is_empty() {
                    rbn_line(inner, name, &text).await;
                }
            } else if b != b'\r' && line.len() < MAX_LINE {
                line.push(b);
            }
        }
        if !logged_in && looks_like_login_prompt(&String::from_utf8_lossy(&line)) {
            if let Err(e) = wr.write_all(format!("{login}\r\n").as_bytes()).await {
                return (false, e.to_string());
            }
            line.clear();
            logged_in = true;
            inner.set_status(name, "connected", None, None);
        }
    }
}

async fn rbn_line(inner: &Arc<Inner>, name: &str, text: &str) {
    let Some(spot) = parse_spot_line(text) else {
        return;
    };
    let followed = inner.followed();
    let Some(call) = followed_call(&spot.dx_call, &followed).cloned() else {
        return;
    };
    let Some(band) = band_for_khz(spot.freq_khz) else {
        return;
    };
    let table = inner.dxcc.table().await.ok().flatten();
    let (heard_at, continent) = Inner::place(table.as_deref(), &spot.spotter, spot.grid.as_deref());
    let now = now_unix();
    inner.set_status(name, "connected", None, Some(now));
    inner.record_via(
        Sighting {
            call,
            reported_as: spot.dx_call.clone(),
            band: band.to_owned(),
            mode: mode_in_comment(&spot.comment),
            freq_khz: Some(spot.freq_khz),
            unix: now,
            source: SightingSource::Rbn,
            heard_by: Some(base_call(&spot.spotter).to_owned()),
            heard_at,
            continent,
            snr: snr_in_comment(&spot.comment),
            dx_grid: None,
            comment: None,
        },
        Some(name),
    );
}

// ---------------------------------------------------------------------------------------------

/// Tells clients about changes at most every five seconds, and prunes every minute.
async fn tick(inner: Arc<Inner>) {
    let mut n: u32 = 0;
    loop {
        sleep(Duration::from_secs(5)).await;
        n = n.wrapping_add(1);
        if n.is_multiple_of(12) {
            let now = now_unix();
            let followed = inner.followed();
            lock(&inner.store).prune(now, &followed);
            for q in lock(&inner.arrivals).values_mut() {
                while q.front().is_some_and(|&t| now - t > 3600) {
                    q.pop_front();
                }
            }
        }
        if inner.dirty.swap(false, Ordering::Relaxed) {
            inner.bus.publish(ServerEvent::DxpedChanged);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_and_calls() {
        assert_eq!(
            mode_in_comment("CW    24 dB  28 WPM  CQ").as_deref(),
            Some("CW")
        );
        assert_eq!(
            mode_in_comment("FT8 -12 dB 1500 Hz").as_deref(),
            Some("FT8")
        );
        assert_eq!(mode_in_comment("up 2 tnx qso").as_deref(), None);
        assert_eq!(base_call("KM3T-#"), "KM3T");
        assert_eq!(base_call("VP8/G4ABC"), "G4ABC");
        assert!(only_mode_and_report("FT8 -15 dB"));
        assert!(only_mode_and_report("CW 12dB"));
        assert!(!only_mode_and_report("FT8 F/H up 1000"));
        assert!(!only_mode_and_report("up 2"));
    }

    #[test]
    fn lists_apply() {
        let mut s = Sources::default();
        assert!(apply(&mut s, "ng3k", "<rss></rss>").is_err());
        assert_eq!(
            apply(
                &mut s,
                "clublog",
                r#"[["3G0YM","2026-12-09 01:53:00","6827"]]"#
            ),
            Ok(1)
        );
        assert_eq!(s.clublog[0].call, "3G0YM");
        assert!(apply(&mut s, "livestreams", "not json").is_err());
    }
}
