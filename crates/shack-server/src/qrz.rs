//! QRZ.com: callsign lookups and logbook upload, done by the server so every client shares one
//! login, one cache and one upload queue.
//!
//! - **Settings** are a row of `sync_credentials` (migration 0006). The password and API key are
//!   sealed with the machine key ([`crate::secrets`]) and never sent back to clients.
//! - **Lookups** use QRZ's XML data service: log in for a session key, then ask for callsigns.
//!   A session that has expired is renewed once. Answers are kept in `callsign_lookups` for 30
//!   days, and an older answer is used (marked stale) when QRZ can't be reached.
//! - **Upload** uses the QRZ Logbook API, one QSO per request, following ADIF's
//!   `QRZCOM_QSO_UPLOAD_STATUS`: QSOs with no status (new) or `M` (changed since upload) are
//!   sent, from the chosen start date on, and marked `Y` once QRZ has them. A QSO QRZ refuses
//!   is recorded in `sync_failures` and not tried again until it changes or the user retries.
//!   Upload runs in the background every few minutes and soon after a QSO is logged.
//! - **Completing QSOs from WSJT-X:** when WSJT-X logs a QSO, its callsign is looked up and the
//!   name, QTH, grid and country are filled in where WSJT-X left them empty, just as New QSO
//!   does for a callsign typed by hand. Nothing WSJT-X recorded is replaced.
//!
//! Pulling confirmations back from QRZ is not done yet; see the data model document,
//! Section 12.6.

use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use shackcore::qrz::{
    self, CallsignInfo, QrzSettings, QrzSettingsInput, QrzSyncReport, QrzSyncStatus, QrzTestResult,
    ServiceCheck, SyncFailure, UploadOutcome,
};
use sqlx::{Row, SqlitePool};
use tokio::sync::{Mutex, Notify};

use shackcore::validate;
use shackcore::wsjtx::QsoLoggedEvent;

use crate::events::{EventBus, ServerEvent};
use crate::secrets::MachineKey;
use crate::store;

/// The QSOs waiting for upload, after `FROM`: new (no status) or changed since upload (`M`),
/// on or after the start date (bound first), and not refused since they last changed.
macro_rules! pending_from {
    () => {
        "FROM qsos q WHERE (q.qrz_upload_status IS NULL OR q.qrz_upload_status IN ('', 'M')) \
         AND q.qso_date >= ? \
         AND NOT EXISTS (SELECT 1 FROM sync_failures f WHERE f.service = 'qrz' \
                         AND f.qso_id = q.id AND f.qso_updated_at = q.updated_at)"
    };
}

const SERVICE: &str = "qrz";
/// How long a lookup answer is used before QRZ is asked again.
const CACHE_DAYS: i64 = 30;
/// How often upload runs when nothing prompts it.
const SYNC_EVERY: Duration = Duration::from_secs(5 * 60);
/// After a QSO is logged, upload waits this long, so a burst of edits goes up once.
const SYNC_SETTLE: Duration = Duration::from_secs(20);
/// The most QSOs one run uploads; the rest wait for the next run.
const SYNC_BATCH: i64 = 200;
/// A pause between uploads, to be kind to QRZ.
const UPLOAD_GAP: Duration = Duration::from_millis(250);
const TIMEOUT: Duration = Duration::from_secs(15);

/// Where QRZ's two services are. Tests point these at a stand-in.
#[derive(Debug, Clone)]
pub struct QrzUrls {
    pub xml: String,
    pub logbook: String,
}

impl Default for QrzUrls {
    fn default() -> Self {
        Self {
            xml: "https://xmldata.qrz.com/xml/current/".into(),
            logbook: "https://logbook.qrz.com/api".into(),
        }
    }
}

/// The secrets, sealed together as one JSON object.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Secrets {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) api_key: Option<String>,
}

/// Why a lookup gave no answer.
#[derive(Debug)]
pub enum LookupError {
    /// No username and password, or lookups are switched off.
    NotConfigured,
    /// QRZ doesn't know the callsign.
    NotFound,
    /// QRZ refused (wrong password and so on), with its words.
    Refused(String),
    /// QRZ couldn't be reached and nothing was saved from before.
    Unreachable(String),
    Database(sqlx::Error),
}

impl From<sqlx::Error> for LookupError {
    fn from(e: sqlx::Error) -> Self {
        Self::Database(e)
    }
}

impl std::fmt::Display for LookupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotConfigured => f.write_str(
                "QRZ lookups aren't set up: enter your QRZ username and password in Settings",
            ),
            Self::NotFound => f.write_str("QRZ has no record of that callsign"),
            Self::Refused(e) => write!(f, "QRZ refused the lookup: {e}"),
            Self::Unreachable(e) => write!(f, "QRZ couldn't be reached: {e}"),
            Self::Database(e) => write!(f, "database error: {e}"),
        }
    }
}

struct Inner {
    db: SqlitePool,
    key: MachineKey,
    http: reqwest::Client,
    urls: QrzUrls,
    /// The XML service's session key, once logged in.
    session: Mutex<Option<String>>,
    /// Held while an upload runs, so two never overlap.
    syncing: Mutex<()>,
    /// Wakes the background upload.
    wake: Notify,
}

/// Handle to QRZ lookups and upload.
#[derive(Clone)]
pub struct Qrz {
    inner: Arc<Inner>,
}

impl Qrz {
    /// Builds the handle and starts background upload. Needs a running Tokio runtime.
    pub fn start(db: SqlitePool, key: MachineKey, urls: QrzUrls, events: EventBus) -> Self {
        // TLS uses the ring crypto provider and the operating system's certificate store. ring
        // builds with just the C compiler already needed for SQLite; rustls's preferred
        // aws-lc-rs needs CMake and NASM on Windows. rustls marks ring deprecated only because
        // it lacks post-quantum key exchange, which doesn't matter for these services.
        // Installing the provider twice is harmless.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let http = reqwest::Client::builder()
            .user_agent(concat!("ShackSuite/", env!("CARGO_PKG_VERSION")))
            .timeout(TIMEOUT)
            .build()
            .expect("the HTTP client builds");
        let qrz = Self {
            inner: Arc::new(Inner {
                db,
                key,
                http,
                urls,
                session: Mutex::default(),
                syncing: Mutex::default(),
                wake: Notify::new(),
            }),
        };
        tokio::spawn(complete_logged(qrz.clone(), events.clone()));
        tokio::spawn(background(qrz.clone(), events));
        qrz
    }

    /// Fills in a logged QSO's name, QTH, grid and country from a lookup of its callsign,
    /// where the QSO has none. Returns whether anything was filled in. Lookups that aren't set
    /// up, and callsigns QRZ doesn't know, simply fill in nothing.
    pub async fn complete_qso(&self, id: i64) -> Result<bool, LookupError> {
        let row = sqlx::query("SELECT callsign, name, qth, grid, country FROM qsos WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.inner.db)
            .await?;
        let Some(row) = row else { return Ok(false) };
        let call: String = row.try_get("callsign")?;
        let empty = |column: &str| -> Result<bool, sqlx::Error> {
            Ok(row
                .try_get::<Option<String>, _>(column)?
                .is_none_or(|v| v.trim().is_empty()))
        };
        let wanted = [
            empty("name")?,
            empty("qth")?,
            empty("grid")?,
            empty("country")?,
        ];
        if !wanted.contains(&true) {
            return Ok(false);
        }
        let info = match self.lookup(&call, false).await {
            Ok(info) => info,
            Err(LookupError::NotConfigured | LookupError::NotFound) => return Ok(false),
            Err(e) => return Err(e),
        };
        let text = |v: Option<String>| v.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
        let offered = [
            text(info.name),
            text(info.qth),
            info.grid.and_then(|g| validate::grid(&g).ok()),
            text(info.country),
        ];
        if !wanted.iter().zip(&offered).any(|(w, o)| *w && o.is_some()) {
            return Ok(false);
        }
        // Each column is set only if it is still empty, so a change made meanwhile stands.
        let done = sqlx::query(
            "UPDATE qsos SET \
               name = COALESCE(NULLIF(TRIM(name), ''), ?), \
               qth = COALESCE(NULLIF(TRIM(qth), ''), ?), \
               grid = COALESCE(NULLIF(TRIM(grid), ''), ?), \
               country = COALESCE(NULLIF(TRIM(country), ''), ?) \
             WHERE id = ?",
        )
        .bind(&offered[0])
        .bind(&offered[1])
        .bind(&offered[2])
        .bind(&offered[3])
        .bind(id)
        .execute(&self.inner.db)
        .await?;
        Ok(done.rows_affected() > 0)
    }

    /// Asks for an upload soon (after a QSO is logged or changed).
    pub fn nudge(&self) {
        self.inner.wake.notify_one();
    }

    // -----------------------------------------------------------------------------------------
    // Settings

    async fn row(&self) -> Result<Option<sqlx::sqlite::SqliteRow>, sqlx::Error> {
        sqlx::query("SELECT * FROM sync_credentials WHERE service = ?")
            .bind(SERVICE)
            .fetch_optional(&self.inner.db)
            .await
    }

    /// The stored secrets. Ones that can't be opened (sealed on another computer) count as
    /// not set, so the user is asked for them again.
    fn open_secrets(&self, sealed: Option<Vec<u8>>) -> Secrets {
        sealed
            .and_then(|s| self.inner.key.open(&s).ok())
            .and_then(|plain| serde_json::from_slice(&plain).ok())
            .unwrap_or_default()
    }

    pub(crate) async fn credentials(&self) -> Result<(QrzSettings, Secrets), sqlx::Error> {
        let Some(row) = self.row().await? else {
            return Ok((
                QrzSettings {
                    lookups_enabled: true,
                    ..QrzSettings::default()
                },
                Secrets::default(),
            ));
        };
        let secrets = self.open_secrets(row.try_get("secret")?);
        let settings = QrzSettings {
            username: row.try_get("username")?,
            has_password: secrets.password.is_some(),
            has_api_key: secrets.api_key.is_some(),
            lookups_enabled: row.try_get::<i64, _>("lookups_enabled")? != 0,
            sync_enabled: row.try_get::<i64, _>("sync_enabled")? != 0,
            upload_since: row.try_get("upload_since")?,
        };
        Ok((settings, secrets))
    }

    pub async fn settings(&self) -> Result<QrzSettings, sqlx::Error> {
        Ok(self.credentials().await?.0)
    }

    /// Stores new settings. A password or key left out is kept; an empty one is removed.
    pub async fn put_settings(&self, input: &QrzSettingsInput) -> Result<QrzSettings, sqlx::Error> {
        let (old, mut secrets) = self.credentials().await?;
        let replace = |current: &mut Option<String>, new: &Option<String>| {
            if let Some(new) = new {
                *current = (!new.is_empty()).then(|| new.clone());
            }
        };
        replace(&mut secrets.password, &input.password);
        replace(&mut secrets.api_key, &input.api_key);
        let sealed = self
            .inner
            .key
            .seal(&serde_json::to_vec(&secrets).expect("secrets serialise"));
        // Switching upload on for the first time starts from today unless a date was given.
        let upload_since = match (&input.upload_since, input.sync_enabled && !old.sync_enabled) {
            (Some(d), _) => Some(d.clone()),
            (None, true) => Some(today(&self.inner.db).await?),
            (None, false) => old.upload_since.clone(),
        };
        sqlx::query(
            "INSERT INTO sync_credentials \
             (service, username, secret, lookups_enabled, sync_enabled, upload_since) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
             ON CONFLICT (service) DO UPDATE SET username = ?2, secret = ?3, \
             lookups_enabled = ?4, sync_enabled = ?5, upload_since = ?6",
        )
        .bind(SERVICE)
        .bind(&input.username)
        .bind(sealed)
        .bind(i64::from(input.lookups_enabled))
        .bind(i64::from(input.sync_enabled))
        .bind(upload_since)
        .execute(&self.inner.db)
        .await?;
        // New credentials need a new session.
        *self.inner.session.lock().await = None;
        self.nudge();
        self.settings().await
    }

    // -----------------------------------------------------------------------------------------
    // Lookups

    async fn xml(&self, query: &[(&str, &str)]) -> Result<qrz::XmlReply, String> {
        let text = self
            .inner
            .http
            .get(&self.inner.urls.xml)
            .query(query)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|e| e.without_url().to_string())?
            .text()
            .await
            .map_err(|e| e.to_string())?;
        qrz::parse_xml(&text)
    }

    /// Logs in to the XML service. Ok holds the reply (its key, subscription and message).
    async fn login(&self, username: &str, password: &str) -> Result<qrz::XmlReply, LookupError> {
        let agent = concat!("ShackSuite-", env!("CARGO_PKG_VERSION"));
        let reply = self
            .xml(&[
                ("username", username),
                ("password", password),
                ("agent", agent),
            ])
            .await
            .map_err(LookupError::Unreachable)?;
        match (&reply.session_key, &reply.error) {
            (Some(key), _) => {
                *self.inner.session.lock().await = Some(key.clone());
                Ok(reply)
            }
            (None, Some(e)) => Err(LookupError::Refused(e.clone())),
            (None, None) => Err(LookupError::Refused("no session key in QRZ's reply".into())),
        }
    }

    pub(crate) async fn cached(
        &self,
        call: &str,
    ) -> Result<Option<(CallsignInfo, bool)>, sqlx::Error> {
        let row = sqlx::query(
            "SELECT data, fetched_at >= strftime('%Y-%m-%dT%H:%M:%SZ', 'now', ?) AS fresh \
             FROM callsign_lookups WHERE callsign = ? AND source = ?",
        )
        .bind(format!("-{CACHE_DAYS} days"))
        .bind(call)
        .bind(SERVICE)
        .fetch_optional(&self.inner.db)
        .await?;
        Ok(row.and_then(|r| {
            let data: String = r.try_get("data").ok()?;
            let fresh = r.try_get::<i64, _>("fresh").ok()? != 0;
            Some((serde_json::from_str(&data).ok()?, fresh))
        }))
    }

    /// Looks a callsign up: from the saved answer if it is recent (unless `refresh`), otherwise
    /// from QRZ.
    pub async fn lookup(&self, call: &str, refresh: bool) -> Result<CallsignInfo, LookupError> {
        let call = call.trim().to_ascii_uppercase();
        let (settings, secrets) = self.credentials().await?;
        let cached = self.cached(&call).await?;
        if let Some((info, true)) = &cached
            && !refresh
        {
            return Ok(info.clone());
        }
        let password = secrets.password.filter(|_| settings.lookups_enabled);
        let (Some(password), false) = (password, settings.username.is_empty()) else {
            return match cached {
                Some((info, _)) => Ok(CallsignInfo {
                    stale: true,
                    ..info
                }),
                None => Err(LookupError::NotConfigured),
            };
        };
        match self.ask_qrz(&call, &settings.username, &password).await {
            Ok(info) => {
                sqlx::query(
                    "INSERT INTO callsign_lookups (callsign, source, data, fetched_at) \
                     VALUES (?1, ?2, ?3, ?4) ON CONFLICT (callsign, source) \
                     DO UPDATE SET data = ?3, fetched_at = ?4",
                )
                .bind(&call)
                .bind(SERVICE)
                .bind(serde_json::to_string(&info).expect("lookups serialise"))
                .bind(&info.fetched_at)
                .execute(&self.inner.db)
                .await?;
                Ok(info)
            }
            // When QRZ can't be reached, an older answer is better than none.
            Err(LookupError::Unreachable(e)) => match cached {
                Some((info, _)) => Ok(CallsignInfo {
                    stale: true,
                    ..info
                }),
                None => Err(LookupError::Unreachable(e)),
            },
            Err(e) => Err(e),
        }
    }

    async fn ask_qrz(
        &self,
        call: &str,
        username: &str,
        password: &str,
    ) -> Result<CallsignInfo, LookupError> {
        for attempt in 0..2 {
            let key = self.inner.session.lock().await.clone();
            let key = match key {
                Some(key) => key,
                None => self
                    .login(username, password)
                    .await?
                    .session_key
                    .unwrap_or_default(),
            };
            let reply = self
                .xml(&[("s", &key), ("callsign", call)])
                .await
                .map_err(LookupError::Unreachable)?;
            if reply.session_expired() && attempt == 0 {
                *self.inner.session.lock().await = None;
                continue;
            }
            if let Some(record) = &reply.callsign {
                return Ok(qrz::callsign_info(record, &now(&self.inner.db).await?));
            }
            return Err(if reply.not_found() {
                LookupError::NotFound
            } else {
                LookupError::Refused(reply.error.unwrap_or_else(|| "no record returned".into()))
            });
        }
        Err(LookupError::Refused(
            "the QRZ session couldn't be renewed".into(),
        ))
    }

    // -----------------------------------------------------------------------------------------
    // Testing the settings

    /// Tries the stored settings: logs in for lookups and asks the logbook for its status.
    pub async fn test(&self) -> Result<QrzTestResult, sqlx::Error> {
        let (settings, secrets) = self.credentials().await?;
        let lookups = match (&secrets.password, settings.username.is_empty()) {
            (Some(password), false) => match self.login(&settings.username, password).await {
                Ok(reply) => {
                    let sub = reply.subscription.unwrap_or_default();
                    if sub.eq_ignore_ascii_case("non-subscriber") {
                        ServiceCheck {
                            ok: true,
                            message: "Logged in, but without an XML subscription: QRZ only \
                                      gives names and countries, not addresses or grids."
                                .into(),
                        }
                    } else {
                        ServiceCheck {
                            ok: true,
                            message: format!("Logged in. Subscription runs to {sub}."),
                        }
                    }
                }
                Err(e) => ServiceCheck {
                    ok: false,
                    message: e.to_string(),
                },
            },
            _ => ServiceCheck {
                ok: false,
                message: "Enter your QRZ username and password to look callsigns up.".into(),
            },
        };
        let logbook = match &secrets.api_key {
            None => ServiceCheck {
                ok: false,
                message: "Enter the logbook's API key to upload QSOs.".into(),
            },
            Some(key) => match self.logbook(key, &[("ACTION", "STATUS")]).await {
                Ok(reply) if reply.get("RESULT").map(String::as_str) == Some("OK") => {
                    let book = reply.get("CALLSIGN").cloned().unwrap_or_default();
                    let count = reply.get("COUNT").cloned().unwrap_or_default();
                    ServiceCheck {
                        ok: true,
                        message: format!("Logbook {book} found, holding {count} QSOs."),
                    }
                }
                Ok(reply) => ServiceCheck {
                    ok: false,
                    message: format!(
                        "QRZ refused the API key: {}",
                        reply
                            .get("REASON")
                            .or_else(|| reply.get("RESULT"))
                            .cloned()
                            .unwrap_or_else(|| "no reason given".into())
                    ),
                },
                Err(e) => ServiceCheck {
                    ok: false,
                    message: format!("QRZ couldn't be reached: {e}"),
                },
            },
        };
        Ok(QrzTestResult { lookups, logbook })
    }

    async fn logbook(
        &self,
        key: &str,
        fields: &[(&str, &str)],
    ) -> Result<std::collections::BTreeMap<String, String>, String> {
        let body = self.logbook_text(key, fields).await?;
        Ok(qrz::parse_logbook_reply(&body))
    }

    /// Sends a request to the QRZ Logbook API and returns its answer as text.
    pub(crate) async fn logbook_text(
        &self,
        key: &str,
        fields: &[(&str, &str)],
    ) -> Result<String, String> {
        let mut form = vec![("KEY", key)];
        form.extend_from_slice(fields);
        self.inner
            .http
            .post(&self.inner.urls.logbook)
            .form(&form)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|e| e.without_url().to_string())?
            .text()
            .await
            .map_err(|e| e.to_string())
    }

    // -----------------------------------------------------------------------------------------
    // Upload

    /// How upload stands: settings, last run, what is waiting and what QRZ refused.
    pub async fn sync_status(&self) -> Result<QrzSyncStatus, sqlx::Error> {
        let (settings, _) = self.credentials().await?;
        let row = self.row().await?;
        let get = |name: &str| -> Option<String> { row.as_ref()?.try_get(name).ok()? };
        let pending = if settings.sync_enabled {
            let since = settings.upload_since.clone().unwrap_or_default();
            sqlx::query_scalar(concat!("SELECT COUNT(*) ", pending_from!()))
                .bind(&since)
                .fetch_one(&self.inner.db)
                .await?
        } else {
            0
        };
        let failed = sqlx::query(
            "SELECT f.qso_id, f.error, f.at, q.callsign, q.qso_date, q.time_on \
             FROM sync_failures f JOIN qsos q ON q.id = f.qso_id \
             WHERE f.service = 'qrz' ORDER BY f.at DESC LIMIT 200",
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
        Ok(QrzSyncStatus {
            enabled: settings.sync_enabled,
            last_sync_at: get("last_sync_at"),
            last_sync_status: get("last_sync_status"),
            last_error: get("last_error"),
            pending,
            failed,
        })
    }

    /// Forgets which QSOs QRZ refused, so the next upload tries them again.
    pub async fn retry_failed(&self) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM sync_failures WHERE service = 'qrz'")
            .execute(&self.inner.db)
            .await?;
        self.nudge();
        Ok(())
    }

    /// Uploads what is waiting (up to one batch). Does nothing unless upload is switched on
    /// and an API key is stored.
    pub async fn sync_now(&self) -> Result<QrzSyncReport, sqlx::Error> {
        let _running = self.inner.syncing.lock().await;
        let mut report = QrzSyncReport::default();
        let (settings, secrets) = self.credentials().await?;
        let Some(key) = secrets.api_key.filter(|_| settings.sync_enabled) else {
            report.status = self.sync_status().await?;
            return Ok(report);
        };
        let since = settings.upload_since.clone().unwrap_or_default();
        let waiting: Vec<(i64, Option<String>)> = sqlx::query_as(concat!(
            "SELECT q.id, q.qrz_upload_status ",
            pending_from!(),
            " ORDER BY q.qso_date, q.time_on LIMIT ?"
        ))
        .bind(&since)
        .bind(SYNC_BATCH)
        .fetch_all(&self.inner.db)
        .await?;

        let mut stop: Option<String> = None;
        if !waiting.is_empty() {
            // Check the key first, so a bad key stops the run instead of marking every QSO as
            // refused.
            match self.logbook(&key, &[("ACTION", "STATUS")]).await {
                Ok(reply) if reply.get("RESULT").map(String::as_str) == Some("OK") => {}
                Ok(reply) => {
                    stop = Some(format!(
                        "QRZ refused the API key: {}",
                        reply
                            .get("REASON")
                            .or_else(|| reply.get("RESULT"))
                            .cloned()
                            .unwrap_or_default()
                    ))
                }
                Err(e) => stop = Some(format!("QRZ couldn't be reached: {e}")),
            }
        }
        if stop.is_none() {
            for (i, (id, status)) in waiting.iter().enumerate() {
                let Some(qso) = store::get_qso(&self.inner.db, *id).await? else {
                    continue;
                };
                if i > 0 {
                    tokio::time::sleep(UPLOAD_GAP).await;
                }
                let replacing = status.as_deref() == Some("M");
                let record = qrz::upload_record(&qso);
                let mut fields = vec![("ACTION", "INSERT"), ("ADIF", record.as_str())];
                if replacing {
                    fields.push(("OPTION", "REPLACE"));
                }
                let reply = match self.logbook(&key, &fields).await {
                    Ok(reply) => reply,
                    Err(e) => {
                        stop = Some(format!("QRZ couldn't be reached: {e}"));
                        break;
                    }
                };
                match qrz::upload_outcome(&reply) {
                    UploadOutcome::Accepted | UploadOutcome::AlreadyThere => {
                        mark_uploaded(&self.inner.db, *id).await?;
                        match qrz::upload_outcome(&reply) {
                            UploadOutcome::AlreadyThere => report.already_there += 1,
                            _ if replacing => report.replaced += 1,
                            _ => report.uploaded += 1,
                        }
                    }
                    UploadOutcome::Refused(reason) => {
                        report.refused += 1;
                        sqlx::query(
                            "INSERT INTO sync_failures (service, qso_id, qso_updated_at, error, at) \
                             VALUES ('qrz', ?1, ?2, ?3, strftime('%Y-%m-%dT%H:%M:%SZ', 'now')) \
                             ON CONFLICT (service, qso_id) DO UPDATE SET \
                             qso_updated_at = ?2, error = ?3, at = excluded.at",
                        )
                        .bind(id)
                        .bind(&qso.updated_at)
                        .bind(&reason)
                        .execute(&self.inner.db)
                        .await?;
                    }
                }
            }
        }
        if !waiting.is_empty() || stop.is_some() {
            let summary = format!(
                "{} uploaded, {} replaced, {} already on QRZ, {} refused",
                report.uploaded, report.replaced, report.already_there, report.refused
            );
            sqlx::query(
                "UPDATE sync_credentials SET last_sync_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), \
                 last_sync_status = ?, last_error = ? WHERE service = 'qrz'",
            )
            .bind(summary)
            .bind(&stop)
            .execute(&self.inner.db)
            .await?;
        }
        report.status = self.sync_status().await?;
        Ok(report)
    }
}

async fn mark_uploaded(db: &SqlitePool, id: i64) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE qsos SET qrz_upload_status = 'Y', qrz_upload_date = date('now') WHERE id = ?",
    )
    .bind(id)
    .execute(db)
    .await?;
    sqlx::query("DELETE FROM sync_failures WHERE service = 'qrz' AND qso_id = ?")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

async fn today(db: &SqlitePool) -> Result<String, sqlx::Error> {
    sqlx::query_scalar("SELECT date('now')").fetch_one(db).await
}

async fn now(db: &SqlitePool) -> Result<String, sqlx::Error> {
    sqlx::query_scalar("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now')")
        .fetch_one(db)
        .await
}

/// Completes each QSO WSJT-X logs from a lookup, and tells clients when one changed.
async fn complete_logged(qrz: Qrz, events: EventBus) {
    let mut heard = events.subscribe();
    loop {
        match heard.recv().await {
            Ok(ServerEvent::QsoLogged(QsoLoggedEvent { id: Some(id), .. })) => {
                let (qrz, events) = (qrz.clone(), events.clone());
                tokio::spawn(async move {
                    match qrz.complete_qso(id).await {
                        Ok(true) => events.publish(ServerEvent::QsoUpdated(id)),
                        Ok(false) => {}
                        Err(e) => eprintln!("could not look up QSO {id} on QRZ: {e:?}"),
                    }
                });
            }
            Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
            Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
        }
    }
}

/// Uploads every few minutes, and soon after a QSO is logged by WSJT-X (QSOs logged through
/// the API nudge it directly).
async fn background(qrz: Qrz, events: EventBus) {
    let mut events = events.subscribe();
    loop {
        tokio::select! {
            () = tokio::time::sleep(SYNC_EVERY) => {}
            () = qrz.inner.wake.notified() => tokio::time::sleep(SYNC_SETTLE).await,
            event = events.recv() => match event {
                Ok(ServerEvent::QsoLogged(_)) => tokio::time::sleep(SYNC_SETTLE).await,
                Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
            },
        }
        if let Err(e) = qrz.sync_now().await {
            eprintln!("QRZ upload failed: {e}");
        }
    }
}
