//! Club Log: uploading QSOs and downloading log matches, through Club Log's REST API.
//!
//! - **Settings:** the API token the user made on Club Log is a `sync_credentials` row
//!   (service `clublog`, sealed with the machine key), with the log's callsign as its
//!   username. The rest is the `clublog_settings` row (migration 0020).
//! - **Upload** sends the waiting QSOs (`CLUBLOG_QSO_UPLOAD_STATUS` not `Y` or `N`, on or after
//!   the start date, made as the Club Log callsign) to `POST /qso/batch`, 100 at a time. Those
//!   Club Log created, updated or already had are marked uploaded, keeping Club Log's id for
//!   the QSO (`APP_CLUBLOG_QSOID`); those it rejected go in `sync_failures` and aren't sent
//!   again until they change. A test-mode token stores nothing, so nothing is marked. A QSO
//!   changed after upload (its card received, say) is marked `M` by a trigger (migration 0021)
//!   and sent again; one with a card's status goes as an ADIF record, so Club Log hears of the
//!   card and can close an OQRS request for it.
//! - **Download** pages through `GET /logs/{call}/matches` for the matches Club Log has found
//!   since the last download (with a day's overlap, as Club Log asks) and marks each matched
//!   QSO `APP_CLUBLOG_MATCH = Y`. Nothing is added to the log.
//! - **In the background**, when switched on: upload a minute after QSOs are logged and every
//!   15 minutes if any are waiting; download matches every 6 hours. Club Log asks for no
//!   short timers.
//!
//! Club Log's rules for errors are followed: 401, 403, 404, 409 and 422 aren't retried; a 429
//! waits the full `Retry-After` and tries once more; a 444 stops; a 500 after an upload isn't
//! repeated straight away.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use shackcore::clublog::{
    self, ClublogSettings, ClublogSettingsInput, ClublogStatus, ClublogTestResult,
    ClublogUploadReport,
};
use shackcore::lotw::QslDownloadReport;
use shackcore::qrz::SyncFailure;
use sqlx::{Row, SqlitePool};
use tokio::sync::{Mutex, Notify};

use crate::events::{EventBus, ServerEvent};
use crate::lotw::{QslColumns, apply_qsls};
use crate::secrets::MachineKey;
use crate::store;

const SERVICE: &str = "clublog";
const TIMEOUT: Duration = Duration::from_secs(120);
const DOWNLOAD_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
const UPLOAD_EVERY: Duration = Duration::from_secs(15 * 60);
const UPLOAD_SETTLE: Duration = Duration::from_secs(60);
/// Club Log's limit for one batch.
const BATCH: usize = 100;
/// The most QSOs one pass uploads. In the background the rest wait for the next pass; asked
/// for by hand, passes follow one another until nothing is waiting.
const UPLOAD_MOST: i64 = 2000;
/// A pause between batches: Club Log allows 60 requests a minute.
const BATCH_GAP: Duration = Duration::from_millis(1100);
/// The most pages of matches one download reads.
const MOST_PAGES: usize = 200;
/// The longest `Retry-After` waited for.
const LONGEST_WAIT: Duration = Duration::from_secs(120);

pub const CLUBLOG_COLUMNS: QslColumns = QslColumns {
    rcvd: "",
    rcvd_date: "",
    mark_sent: None,
    extra: Some(("APP_CLUBLOG_MATCH", "APP_CLUBLOG_MATCH_DATE")),
};

/// The QSOs waiting for upload, after `FROM`: binds the start date, then the callsign twice.
macro_rules! pending_from {
    () => {
        "FROM qsos q WHERE COALESCE(q.clublog_upload_status, '') NOT IN ('Y', 'N') \
         AND q.qso_date >= ? \
         AND (? = '' OR q.station_callsign IS NULL OR q.station_callsign = '' \
              OR UPPER(q.station_callsign) = ?) \
         AND NOT EXISTS (SELECT 1 FROM sync_failures f WHERE f.service = 'clublog' \
                         AND f.qso_id = q.id AND f.qso_updated_at = q.updated_at)"
    };
}

/// Where Club Log's API is. Tests point it at a stand-in.
#[derive(Debug, Clone)]
pub struct ClublogUrls {
    /// `https://clublog.org/api/v1`, with no slash at the end.
    pub api: String,
}

impl Default for ClublogUrls {
    fn default() -> Self {
        Self {
            api: "https://clublog.org/api/v1".into(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Secrets {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    token: Option<String>,
}

/// Why a run didn't happen or failed.
#[derive(Debug)]
pub enum ClublogError {
    Problem(String),
    Database(sqlx::Error),
}

impl From<sqlx::Error> for ClublogError {
    fn from(e: sqlx::Error) -> Self {
        Self::Database(e)
    }
}

impl std::fmt::Display for ClublogError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Problem(p) => f.write_str(p),
            Self::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

struct Inner {
    db: SqlitePool,
    key: MachineKey,
    http: reqwest::Client,
    urls: ClublogUrls,
    events: EventBus,
    running: Mutex<()>,
    busy: AtomicBool,
    wake: Notify,
    /// Club Log answered 444: stop talking to it until the server restarts.
    stopped: AtomicBool,
}

/// Handle to Club Log sync.
#[derive(Clone)]
pub struct Clublog {
    inner: Arc<Inner>,
}

/// A reply from Club Log.
struct Reply {
    status: u16,
    body: Value,
    text: String,
}

impl Clublog {
    pub fn start(db: SqlitePool, key: MachineKey, urls: ClublogUrls, events: EventBus) -> Self {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let http = reqwest::Client::builder()
            .timeout(TIMEOUT)
            .build()
            .expect("the HTTP client builds");
        let clublog = Self {
            inner: Arc::new(Inner {
                db,
                key,
                http,
                urls,
                events: events.clone(),
                running: Mutex::default(),
                busy: AtomicBool::new(false),
                wake: Notify::new(),
                stopped: AtomicBool::new(false),
            }),
        };
        tokio::spawn(background(clublog.clone(), events));
        clublog
    }

    pub fn nudge(&self) {
        self.inner.wake.notify_one();
    }

    // -----------------------------------------------------------------------------------------
    // Settings

    async fn secrets(&self) -> Result<(String, Secrets), sqlx::Error> {
        let row = sqlx::query("SELECT username, secret FROM sync_credentials WHERE service = ?")
            .bind(SERVICE)
            .fetch_optional(&self.inner.db)
            .await?;
        let Some(row) = row else {
            return Ok((String::new(), Secrets::default()));
        };
        let sealed: Option<Vec<u8>> = row.try_get("secret")?;
        let secrets = sealed
            .and_then(|s| self.inner.key.open(&s).ok())
            .and_then(|plain| serde_json::from_slice(&plain).ok())
            .unwrap_or_default();
        Ok((row.try_get("username")?, secrets))
    }

    pub async fn settings(&self) -> Result<ClublogSettings, sqlx::Error> {
        let (callsign, secrets) = self.secrets().await?;
        let row = sqlx::query("SELECT * FROM clublog_settings WHERE id = 1")
            .fetch_one(&self.inner.db)
            .await?;
        Ok(ClublogSettings {
            callsign,
            has_token: secrets.token.is_some(),
            upload_since: row.try_get("upload_since")?,
            auto_upload: row.try_get::<i64, _>("auto_upload")? != 0,
            auto_download: row.try_get::<i64, _>("auto_download")? != 0,
        })
    }

    pub async fn put_settings(
        &self,
        input: ClublogSettingsInput,
    ) -> Result<ClublogSettings, ClublogError> {
        let input = input.validated().map_err(ClublogError::Problem)?;
        let old = self.settings().await?;
        let (_, mut secrets) = self.secrets().await?;
        if let Some(new) = &input.token {
            secrets.token = (!new.is_empty()).then(|| new.clone());
        }
        if (input.auto_download || input.auto_upload) && secrets.token.is_none() {
            return Err(ClublogError::Problem(
                "enter your Club Log API token before switching upload or download on".into(),
            ));
        }
        let sealed = self
            .inner
            .key
            .seal(&serde_json::to_vec(&secrets).expect("secrets serialise"));
        sqlx::query(
            "INSERT INTO sync_credentials (service, username, secret, lookups_enabled, sync_enabled) \
             VALUES (?1, ?2, ?3, 0, ?4) \
             ON CONFLICT (service) DO UPDATE SET username = ?2, secret = ?3, sync_enabled = ?4",
        )
        .bind(SERVICE)
        .bind(&input.callsign)
        .bind(sealed)
        .bind(i64::from(input.auto_upload || input.auto_download))
        .execute(&self.inner.db)
        .await?;
        let upload_since = match (&input.upload_since, input.auto_upload && !old.auto_upload) {
            (Some(d), _) => Some(d.clone()),
            (None, true) if old.upload_since.is_none() => Some(today(&self.inner.db).await?),
            _ => old.upload_since.clone(),
        };
        sqlx::query(
            "UPDATE clublog_settings SET upload_since = ?, auto_upload = ?, auto_download = ? \
             WHERE id = 1",
        )
        .bind(&upload_since)
        .bind(i64::from(input.auto_upload))
        .bind(i64::from(input.auto_download))
        .execute(&self.inner.db)
        .await?;
        // A new token deserves a fresh start.
        self.inner.stopped.store(false, Ordering::Relaxed);
        self.nudge();
        Ok(self.settings().await?)
    }

    async fn pending(&self, settings: &ClublogSettings) -> Result<i64, sqlx::Error> {
        let Some(since) = &settings.upload_since else {
            return Ok(0);
        };
        sqlx::query_scalar(concat!("SELECT COUNT(*) ", pending_from!()))
            .bind(since)
            .bind(&settings.callsign)
            .bind(&settings.callsign)
            .fetch_one(&self.inner.db)
            .await
    }

    pub async fn status(&self) -> Result<ClublogStatus, sqlx::Error> {
        let settings = self.settings().await?;
        let row = sqlx::query(
            "SELECT matches_since, last_download, last_upload, last_error, last_reply \
             FROM clublog_settings WHERE id = 1",
        )
        .fetch_one(&self.inner.db)
        .await?;
        let text = |name: &str| -> Option<String> { row.try_get(name).ok().flatten() };
        let (uploaded, matched): (i64, i64) = sqlx::query_as(
            "SELECT COALESCE(SUM(clublog_upload_status IN ('Y', 'M')), 0), \
                    COALESCE(SUM(json_extract(extra_fields, '$.APP_CLUBLOG_MATCH') = 'Y'), 0) \
             FROM qsos",
        )
        .fetch_one(&self.inner.db)
        .await?;
        let failed = sqlx::query(
            "SELECT f.qso_id, f.error, f.at, q.callsign, q.qso_date, q.time_on \
             FROM sync_failures f JOIN qsos q ON q.id = f.qso_id \
             WHERE f.service = 'clublog' ORDER BY f.at DESC LIMIT 200",
        )
        .fetch_all(&self.inner.db)
        .await?
        .iter()
        .map(|r| {
            Ok(SyncFailure {
                qso_id: r.try_get("qso_id")?,
                callsign: r.try_get("callsign")?,
                qso_date: r.try_get("qso_date")?,
                time_on: r.try_get("time_on")?,
                error: r.try_get("error")?,
                at: r.try_get("at")?,
            })
        })
        .collect::<Result<_, sqlx::Error>>()?;
        Ok(ClublogStatus {
            pending_upload: self.pending(&settings).await?,
            uploaded,
            matched,
            matches_since: text("matches_since"),
            last_download: text("last_download").and_then(|j| serde_json::from_str(&j).ok()),
            last_upload: text("last_upload").and_then(|j| serde_json::from_str(&j).ok()),
            failed,
            last_error: text("last_error"),
            last_reply: text("last_reply"),
            busy: self.inner.busy.load(Ordering::Relaxed),
            settings,
        })
    }

    async fn record(&self, column: &str, value: Option<&str>) -> Result<(), sqlx::Error> {
        let sql = format!("UPDATE clublog_settings SET {column} = ? WHERE id = 1");
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(value)
            .execute(&self.inner.db)
            .await?;
        Ok(())
    }

    pub async fn retry_failed(&self) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM sync_failures WHERE service = 'clublog'")
            .execute(&self.inner.db)
            .await?;
        self.nudge();
        Ok(())
    }

    // -----------------------------------------------------------------------------------------
    // Talking to Club Log

    /// The callsign and token, or what's missing.
    async fn login(&self) -> Result<(String, String), ClublogError> {
        let (callsign, secrets) = self.secrets().await?;
        match secrets.token {
            Some(t) if !callsign.is_empty() => Ok((callsign, t)),
            _ => Err(ClublogError::Problem(
                "enter your Club Log callsign and API token in Settings first".into(),
            )),
        }
    }

    /// Sends a request, waiting out one 429, and returns the reply whatever its status.
    async fn send(
        &self,
        method: reqwest::Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<&Value>,
    ) -> Result<Reply, ClublogError> {
        if self.inner.stopped.load(Ordering::Relaxed) {
            return Err(ClublogError::Problem(
                "Club Log refused this computer's connections (HTTP 444), so the Logbook has \
                 stopped talking to it. Contact Club Log's helpdesk; saving the Club Log \
                 settings again starts afresh"
                    .into(),
            ));
        }
        let (callsign, token) = self.login().await?;
        let url = format!("{}{path}", self.inner.urls.api);
        let agent = format!("ShackSuite/{} ({callsign})", env!("CARGO_PKG_VERSION"));
        let mut waited = false;
        loop {
            let mut request = self
                .inner
                .http
                .request(method.clone(), &url)
                .bearer_auth(&token)
                .header(reqwest::header::USER_AGENT, &agent)
                .header(reqwest::header::ACCEPT, "application/json")
                .query(query);
            if let Some(b) = body {
                request = request
                    .header(reqwest::header::CONTENT_TYPE, "application/json")
                    .body(b.to_string());
            }
            let response = request.send().await.map_err(|e| {
                ClublogError::Problem(format!("Club Log couldn't be reached: {}", e.without_url()))
            })?;
            let status = response.status().as_u16();
            if status == 429 && !waited {
                let wait = response
                    .headers()
                    .get(reqwest::header::RETRY_AFTER)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.trim().parse::<u64>().ok())
                    .map(Duration::from_secs)
                    .unwrap_or(Duration::from_secs(60));
                if wait > LONGEST_WAIT {
                    return Err(ClublogError::Problem(format!(
                        "Club Log's limit for today has been reached (it asks to wait {} \
                         minutes); try again later",
                        wait.as_secs() / 60
                    )));
                }
                waited = true;
                tokio::time::sleep(wait).await;
                continue;
            }
            if status == 444 {
                self.inner.stopped.store(true, Ordering::Relaxed);
            }
            let text = response.text().await.unwrap_or_default();
            let body = serde_json::from_str(&text).unwrap_or(Value::Null);
            return Ok(Reply { status, body, text });
        }
    }

    /// The problem a failed reply describes, in words.
    fn problem(&self, reply: &Reply, doing: &str) -> String {
        let said = clublog::error_message(&reply.body);
        let what = match reply.status {
            401 => "Club Log didn't accept the API token (check it, or make a new one)".into(),
            403 => "the callsign isn't on the account the token belongs to, or Club Log has \
                    suspended it"
                .into(),
            404 => "Club Log doesn't know that log".into(),
            429 => "Club Log's limit was reached; try again later".into(),
            444 => "Club Log refused this computer's connections".into(),
            s if s >= 500 => format!("Club Log had a problem (HTTP {s}); try again later"),
            s => format!("Club Log refused {doing} (HTTP {s})"),
        };
        match said {
            Some(m) => format!("{what}: {m}"),
            None => what,
        }
    }

    async fn keep_reply(&self, reply: &Reply) -> Result<(), sqlx::Error> {
        let start: String = reply.text.chars().take(2000).collect();
        self.record("last_reply", Some(&start)).await
    }

    // -----------------------------------------------------------------------------------------
    // Checking

    /// Checks the token with `GET /me/usage`, which costs nothing from the allowances that
    /// matter.
    pub async fn test(&self) -> Result<ClublogTestResult, sqlx::Error> {
        let mut result = ClublogTestResult::default();
        match self
            .send(
                reqwest::Method::GET,
                "/me/usage",
                &[("days", "1".into())],
                None,
            )
            .await
        {
            Err(ClublogError::Database(e)) => return Err(e),
            Err(ClublogError::Problem(p)) => result.message = p,
            Ok(reply) if (200..300).contains(&reply.status) => {
                result.ok = true;
                result.message = "Club Log accepted the token".into();
            }
            Ok(reply) => result.message = self.problem(&reply, "the check"),
        }
        Ok(result)
    }

    // -----------------------------------------------------------------------------------------
    // Download

    pub async fn download(&self, full: bool) -> Result<QslDownloadReport, ClublogError> {
        let _running = self.inner.running.lock().await;
        self.inner.busy.store(true, Ordering::Relaxed);
        let result = self.download_inner(full).await;
        self.inner.busy.store(false, Ordering::Relaxed);
        if let Err(e) = &result {
            // The time counts as a try, so the background waits its hours before the next.
            sqlx::query(
                "UPDATE clublog_settings SET last_error = ?, \
                 last_download_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = 1",
            )
            .bind(e.to_string())
            .execute(&self.inner.db)
            .await?;
        }
        result
    }

    async fn download_inner(&self, full: bool) -> Result<QslDownloadReport, ClublogError> {
        let (callsign, _) = self.login().await?;
        let since: Option<String> =
            sqlx::query_scalar("SELECT matches_since FROM clublog_settings WHERE id = 1")
                .fetch_one(&self.inner.db)
                .await?;
        // A day's overlap, as Club Log asks: matching twice is harmless.
        let started: String =
            sqlx::query_scalar("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-1 day')")
                .fetch_one(&self.inner.db)
                .await?;
        let mut qsls = Vec::new();
        let mut cursor: Option<String> = None;
        for page in 0.. {
            if page >= MOST_PAGES {
                break;
            }
            let mut query = vec![("limit", "500".to_owned())];
            if let Some(s) = since.as_ref().filter(|_| !full) {
                query.push(("since", s.clone()));
            }
            if let Some(c) = &cursor {
                query.push(("cursor", c.clone()));
            }
            let reply = self
                .send(
                    reqwest::Method::GET,
                    &format!("/logs/{callsign}/matches"),
                    &query,
                    None,
                )
                .await?;
            if !(200..300).contains(&reply.status) {
                return Err(ClublogError::Problem(self.problem(&reply, "the request")));
            }
            let page = match clublog::match_page(&reply.body) {
                Ok(p) => p,
                Err(e) => {
                    self.keep_reply(&reply).await?;
                    return Err(ClublogError::Problem(e));
                }
            };
            if page.matches.iter().any(Option::is_none) {
                self.keep_reply(&reply).await?;
            }
            qsls.extend(page.matches);
            match page.next_cursor {
                Some(c) => cursor = Some(c),
                None => break,
            }
        }
        let mut report = apply_qsls(&self.inner.db, &qsls, &CLUBLOG_COLUMNS).await?;
        report.at = now(&self.inner.db).await?;
        sqlx::query(
            "UPDATE clublog_settings SET matches_since = ?, last_download_at = ?, \
             last_download = ?, last_error = NULL WHERE id = 1",
        )
        .bind(&started)
        .bind(&report.at)
        .bind(serde_json::to_string(&report).ok())
        .execute(&self.inner.db)
        .await?;
        if report.confirmed > 0 || report.details_added > 0 {
            self.inner.events.publish(ServerEvent::LogChanged);
        }
        Ok(report)
    }

    // -----------------------------------------------------------------------------------------
    // Upload

    /// Uploads what is waiting: one pass of up to 2,000 QSOs, or with `whole` pass after pass
    /// until nothing is left (a whole log, say).
    pub async fn upload(&self, whole: bool) -> Result<ClublogUploadReport, ClublogError> {
        let _running = self.inner.running.lock().await;
        self.inner.busy.store(true, Ordering::Relaxed);
        let mut total = ClublogUploadReport::default();
        let result = loop {
            match self.upload_inner().await {
                Err(ClublogError::Problem(p)) if total.marked_sent > 0 => {
                    break Err(ClublogError::Problem(format!(
                        "{p} ({} QSOs were uploaded before this; the rest are still waiting)",
                        total.marked_sent
                    )));
                }
                Err(e) => break Err(e),
                Ok(r) => {
                    let done = !whole
                        || r.qsos < UPLOAD_MOST as u64
                        || r.test_mode
                        || r.marked_sent + r.rejected == 0;
                    total.qsos += r.qsos;
                    total.created += r.created;
                    total.updated += r.updated;
                    total.duplicates += r.duplicates;
                    total.rejected += r.rejected;
                    total.marked_sent += r.marked_sent;
                    total.test_mode |= r.test_mode;
                    for w in r.warnings {
                        if total.warnings.len() < 50 {
                            total.warnings.push(w);
                        }
                    }
                    total.at = r.at;
                    if done {
                        summarise(&mut total);
                        break Ok(total);
                    }
                }
            }
        };
        self.inner.busy.store(false, Ordering::Relaxed);
        match &result {
            Err(e) => self.record("last_error", Some(&e.to_string())).await?,
            Ok(report) => {
                sqlx::query(
                    "UPDATE clublog_settings SET last_upload_at = ?, last_upload = ?, \
                     last_error = NULL WHERE id = 1",
                )
                .bind(&report.at)
                .bind(serde_json::to_string(report).ok())
                .execute(&self.inner.db)
                .await?;
            }
        }
        if result.as_ref().is_ok_and(|r| r.marked_sent > 0) {
            self.inner.events.publish(ServerEvent::LogChanged);
        }
        result
    }

    async fn upload_inner(&self) -> Result<ClublogUploadReport, ClublogError> {
        let settings = self.settings().await?;
        self.login().await?;
        let Some(since) = settings.upload_since.clone() else {
            return Err(ClublogError::Problem(
                "set the date to upload from in Settings first".into(),
            ));
        };
        let ids: Vec<i64> = sqlx::query_scalar(concat!(
            "SELECT q.id ",
            pending_from!(),
            " ORDER BY q.qso_date, q.time_on LIMIT ?"
        ))
        .bind(&since)
        .bind(&settings.callsign)
        .bind(&settings.callsign)
        .bind(UPLOAD_MOST)
        .fetch_all(&self.inner.db)
        .await?;
        let mut report = ClublogUploadReport {
            qsos: ids.len() as u64,
            ..ClublogUploadReport::default()
        };
        let mut outgoing: Vec<(i64, Value)> = Vec::new();
        for id in &ids {
            if let Some(qso) = store::get_qso(&self.inner.db, *id).await? {
                match upload_item(&qso, &settings.callsign) {
                    Some(item) => outgoing.push((*id, item)),
                    None => {
                        report.rejected += 1;
                        self.record_failure(*id, "it has no band or no time, which Club Log needs")
                            .await?;
                    }
                }
            }
        }
        for (n, batch) in outgoing.chunks(BATCH).enumerate() {
            if n > 0 {
                tokio::time::sleep(BATCH_GAP).await;
            }
            let body = json!({ "qsos": batch.iter().map(|(_, v)| v).collect::<Vec<_>>() });
            let reply = self
                .send(reqwest::Method::POST, "/qso/batch", &[], Some(&body))
                .await?;
            if !(200..300).contains(&reply.status) {
                return Err(ClublogError::Problem(self.problem(&reply, "the QSOs")));
            }
            let results = match clublog::batch_results(&reply.body, batch.len()) {
                Ok(r) => r,
                Err(e) => {
                    self.keep_reply(&reply).await?;
                    return Err(ClublogError::Problem(format!(
                        "{e}. Club Log may have stored them; nothing was marked, and the next \
                         upload will send them again (Club Log reports repeats as duplicates)"
                    )));
                }
            };
            let date = today(&self.inner.db).await?;
            for ((id, _), result) in batch.iter().zip(&results) {
                if result.test_mode {
                    report.test_mode = true;
                }
                if let Some(m) = &result.message
                    && report.warnings.len() < 50
                    && result.stored()
                    && !routine(m)
                {
                    report.warnings.push(m.clone());
                }
                match result.status.as_str() {
                    "created" => report.created += 1,
                    "updated" => report.updated += 1,
                    "duplicate" => report.duplicates += 1,
                    _ => {}
                }
                if result.stored() {
                    if !result.test_mode {
                        self.mark_sent(*id, &date, result.qsoid).await?;
                        report.marked_sent += 1;
                    }
                } else {
                    report.rejected += 1;
                    let why = result
                        .message
                        .clone()
                        .unwrap_or_else(|| format!("Club Log answered {:?}", result.status));
                    self.record_failure(*id, &why).await?;
                }
            }
        }
        summarise(&mut report);
        report.at = now(&self.inner.db).await?;
        Ok(report)
    }

    async fn mark_sent(&self, id: i64, date: &str, qsoid: Option<i64>) -> Result<(), sqlx::Error> {
        let mut q = sqlx::QueryBuilder::new(
            "UPDATE qsos SET clublog_upload_status = 'Y', clublog_upload_date = ",
        );
        q.push_bind(date);
        if let Some(qsoid) = qsoid {
            q.push(
                ", extra_fields = json_set(COALESCE(extra_fields, '{}'), '$.APP_CLUBLOG_QSOID', ",
            )
            .push_bind(qsoid.to_string())
            .push(")");
        }
        q.push(" WHERE id = ").push_bind(id);
        q.build().execute(&self.inner.db).await?;
        Ok(())
    }

    async fn record_failure(&self, id: i64, why: &str) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO sync_failures (service, qso_id, qso_updated_at, error, at) \
             SELECT 'clublog', id, updated_at, ?, strftime('%Y-%m-%dT%H:%M:%SZ', 'now') \
             FROM qsos WHERE id = ? \
             ON CONFLICT (service, qso_id) DO UPDATE SET \
               qso_updated_at = excluded.qso_updated_at, error = excluded.error, at = excluded.at",
        )
        .bind(why)
        .bind(id)
        .execute(&self.inner.db)
        .await?;
        Ok(())
    }
}

/// Whether Club Log's note on a QSO only restates what happened to it ("Updated QSO",
/// "Dupe"), which the counts already say, rather than warning of something.
fn routine(message: &str) -> bool {
    let m = message.trim().trim_end_matches('.').to_ascii_lowercase();
    matches!(
        m.as_str(),
        "updated qso"
            | "updated"
            | "dupe"
            | "duplicate"
            | "duplicate qso"
            | "created"
            | "qso created"
            | "created qso"
            | "ok"
            | "qso ok"
            | "qso modified"
            | "modified"
    )
}

/// What an upload did, in words.
fn summarise(report: &mut ClublogUploadReport) {
    let mut parts = vec![format!("{} added", report.created)];
    if report.updated > 0 {
        parts.push(format!("{} updated", report.updated));
    }
    if report.duplicates > 0 {
        parts.push(format!("{} already on Club Log", report.duplicates));
    }
    if report.rejected > 0 {
        parts.push(format!("{} refused", report.rejected));
    }
    report.message = if report.qsos == 0 {
        "nothing to upload".into()
    } else if report.test_mode {
        format!(
            "test token: Club Log checked them and stored nothing ({})",
            parts.join(", ")
        )
    } else {
        parts.join(", ")
    };
}

/// One QSO as Club Log's `POST /qso` takes it, or `None` without a band or time.
fn upload_item(qso: &shackcore::qso::Qso, callsign: &str) -> Option<Value> {
    let d = &qso.data;
    let date = d.qso_date.as_deref()?;
    let time = d.time_on.as_deref()?;
    let time = if time.len() == 5 {
        format!("{time}:00")
    } else {
        time.to_owned()
    };
    let band = d.band.as_deref().filter(|b| !b.is_empty())?;
    let mut item = json!({
        "call": callsign,
        "dxcall": d.callsign.as_deref()?,
        "datetime": format!("{date}T{time}Z"),
        "band": band,
        "mode": d.mode.as_deref()?,
    });
    let o = item.as_object_mut().expect("an object");
    let mut put = |name: &str, value: Option<Value>| {
        if let Some(v) = value {
            o.insert(name.to_owned(), v);
        }
    };
    put("freq", d.freq.map(Value::from));
    let text = |v: &Option<String>| {
        v.as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(|s| Value::from(s.trim()))
    };
    put("submode", text(&d.submode));
    put("rst_sent", text(&d.rst_sent));
    put("rst_rcvd", text(&d.rst_rcvd));
    put("grid", text(&d.grid));
    put("prop_mode", text(&d.propagation_mode));
    put("sat_name", text(&d.sat_name));
    // Club Log's fields for one QSO have no place for the card, which Club Log uses to close
    // OQRS requests, so a QSO with a card sent or received goes as an ADIF record instead.
    let card = |v: &Option<String>| {
        v.as_deref()
            .is_some_and(|l| !l.trim().is_empty() && l != "N")
    };
    if card(&d.qsl_sent) || card(&d.qsl_rcvd) {
        let adif = adif_record(qso, callsign, band, date, &time);
        return Some(json!({ "call": callsign, "adif": adif }));
    }
    Some(item)
}

/// One QSO as an ADIF record, with the card's status.
fn adif_record(
    qso: &shackcore::qso::Qso,
    callsign: &str,
    band: &str,
    date: &str,
    time: &str,
) -> String {
    let d = &qso.data;
    let mut out = String::new();
    let mut field = |name: &str, value: Option<String>| {
        if let Some(v) = value.filter(|v| !v.trim().is_empty()) {
            let v = v.trim();
            out.push_str(&format!("<{name}:{}>{v}", v.len()));
        }
    };
    let compact = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
    field("STATION_CALLSIGN", Some(callsign.to_owned()));
    field("CALL", d.callsign.clone());
    field("QSO_DATE", Some(compact(date)));
    field("TIME_ON", Some(compact(time)));
    field("BAND", Some(band.to_owned()));
    field("FREQ", d.freq.map(|f| f.to_string()));
    field("MODE", d.mode.clone());
    field("SUBMODE", d.submode.clone());
    field("RST_SENT", d.rst_sent.clone());
    field("RST_RCVD", d.rst_rcvd.clone());
    field("GRIDSQUARE", d.grid.clone());
    field("PROP_MODE", d.propagation_mode.clone());
    field("SAT_NAME", d.sat_name.clone());
    field("QSL_SENT", d.qsl_sent.clone());
    field("QSLSDATE", d.qsl_sent_date.as_deref().map(compact));
    field("QSL_SENT_VIA", d.qsl_sent_via.clone());
    field("QSL_RCVD", d.qsl_rcvd.clone());
    field("QSLRDATE", d.qsl_rcvd_date.as_deref().map(compact));
    field("QSL_RCVD_VIA", d.qsl_rcvd_via.clone());
    out.push_str("<EOR>");
    out
}

async fn today(db: &SqlitePool) -> Result<String, sqlx::Error> {
    sqlx::query_scalar("SELECT date('now')").fetch_one(db).await
}

async fn now(db: &SqlitePool) -> Result<String, sqlx::Error> {
    sqlx::query_scalar("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now')")
        .fetch_one(db)
        .await
}

async fn since_download(db: &SqlitePool) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT CAST(strftime('%s', 'now') AS INTEGER) \
              - CAST(strftime('%s', last_download_at) AS INTEGER) \
         FROM clublog_settings WHERE id = 1",
    )
    .fetch_one(db)
    .await
}

async fn background(clublog: Clublog, events: EventBus) {
    let wake = clublog.clone();
    tokio::spawn(async move {
        let mut heard = events.subscribe();
        loop {
            match heard.recv().await {
                Ok(ServerEvent::QsoLogged(_)) => wake.nudge(),
                Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                Err(_) => return,
            }
        }
    });
    tokio::time::sleep(Duration::from_secs(30)).await;
    loop {
        let nudged = tokio::select! {
            () = clublog.inner.wake.notified() => true,
            () = tokio::time::sleep(UPLOAD_EVERY) => false,
        };
        if nudged {
            tokio::time::sleep(UPLOAD_SETTLE).await;
        }
        let Ok(settings) = clublog.settings().await else {
            continue;
        };
        if clublog.inner.stopped.load(Ordering::Relaxed) {
            continue;
        }
        // After a failed run, wait for the user rather than repeating it every 15 minutes.
        let failed_last: Option<String> =
            sqlx::query_scalar("SELECT last_error FROM clublog_settings WHERE id = 1")
                .fetch_one(&clublog.inner.db)
                .await
                .unwrap_or(None);
        if settings.auto_upload
            && clublog.pending(&settings).await.unwrap_or(0) > 0
            && (failed_last.is_none() || nudged)
            && let Err(e) = clublog.upload(false).await
        {
            eprintln!("Club Log upload: {e}");
        }
        if settings.auto_download {
            let due = match since_download(&clublog.inner.db).await {
                Ok(Some(secs)) => secs >= DOWNLOAD_EVERY.as_secs() as i64,
                Ok(None) => true,
                Err(_) => false,
            };
            if due && let Err(e) = clublog.download(false).await {
                eprintln!("Club Log download: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::routine;

    #[test]
    fn routine_notes_are_not_warnings() {
        assert!(routine("Updated QSO"));
        assert!(routine("Dupe"));
        assert!(!routine("Frequency outside the band; band kept"));
    }
}
