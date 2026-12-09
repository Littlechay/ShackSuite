//! eQSL.cc: uploading QSOs and downloading the eQSLs other stations have sent.
//!
//! - **Settings:** the username (the callsign) and password are a `sync_credentials` row, the
//!   password sealed with the machine key. Everything else is the `eqsl_settings` row
//!   (migration 0018).
//! - **Upload** posts the waiting QSOs (`EQSL_QSL_SENT` not `Y` or `I`, on or after the upload
//!   start date, made as the upload callsign) to `ImportADIF.cfm`, up to 200 at a time. QSOs
//!   eQSL added or already had are marked sent. If eQSL refused any, the batch is sent again
//!   one QSO at a time to find which; those are recorded in `sync_failures` and not tried
//!   again until they change or the user asks.
//! - **Download** asks `DownloadInBox.cfm` for the eQSLs that reached eQSL since the last
//!   download, fetches the ADIF file it builds, and matches each card to a QSO in the log as
//!   LoTW confirmations are matched. A match is marked `EQSL_QSL_RCVD = Y` and gains the
//!   sender's grid if the log has none. Nothing is added to the log.
//! - **In the background**, when switched on: upload a minute after QSOs are logged and every
//!   15 minutes if any are waiting; download every 3 hours.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use shackcore::adif;
use shackcore::eqsl::{
    self, EqslSettings, EqslSettingsInput, EqslStatus, EqslTestResult, EqslUploadReport, InboxReply,
};
use shackcore::lotw::QslDownloadReport;
use shackcore::qrz::SyncFailure;
use sqlx::{Row, SqlitePool};
use tokio::sync::{Mutex, Notify};

use crate::events::{EventBus, ServerEvent};
use crate::lotw::{QslColumns, apply_qsls};
use crate::secrets::MachineKey;
use crate::store;

const SERVICE: &str = "eqsl";
const TIMEOUT: Duration = Duration::from_secs(120);
/// eQSL builds the inbox file before answering; a first download of a big inbox takes a while.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(15 * 60);
const DOWNLOAD_EVERY: Duration = Duration::from_secs(3 * 60 * 60);
const UPLOAD_EVERY: Duration = Duration::from_secs(15 * 60);
/// After a QSO is logged, upload waits this long, so a burst goes up together.
const UPLOAD_SETTLE: Duration = Duration::from_secs(60);
/// QSOs per file sent to eQSL.
const UPLOAD_BATCH: i64 = 200;
/// The most QSOs one pass uploads. In the background the rest wait for the next pass; asked
/// for by hand, passes follow one another until nothing is waiting.
const UPLOAD_MOST: i64 = 2000;
/// A pause between requests, to be kind to eQSL.
const GAP: Duration = Duration::from_millis(500);

pub const EQSL_COLUMNS: QslColumns = QslColumns {
    rcvd: "eqsl_qsl_rcvd",
    rcvd_date: "eqsl_rcvd_date",
    mark_sent: None,
    extra: None,
};

/// The QSOs waiting for upload, after `FROM`: binds the start date, then the callsign twice.
macro_rules! pending_from {
    () => {
        "FROM qsos q WHERE COALESCE(q.eqsl_qsl_sent, '') NOT IN ('Y', 'I') \
         AND q.qso_date >= ? \
         AND (? = '' OR q.station_callsign IS NULL OR q.station_callsign = '' \
              OR UPPER(q.station_callsign) = ?) \
         AND NOT EXISTS (SELECT 1 FROM sync_failures f WHERE f.service = 'eqsl' \
                         AND f.qso_id = q.id AND f.qso_updated_at = q.updated_at)"
    };
}

/// Where eQSL's programs are. Tests point them at a stand-in.
#[derive(Debug, Clone)]
pub struct EqslUrls {
    pub upload: String,
    pub inbox: String,
    /// The waits before each retry after a 502, 503 or 504; one retry per entry.
    pub busy_retries: Vec<Duration>,
    /// The pause between requests.
    pub gap: Duration,
}

impl Default for EqslUrls {
    fn default() -> Self {
        Self {
            upload: "https://www.eqsl.cc/qslcard/ImportADIF.cfm".into(),
            inbox: "https://www.eqsl.cc/qslcard/DownloadInBox.cfm".into(),
            busy_retries: vec![Duration::from_secs(10), Duration::from_secs(30)],
            gap: GAP,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Secrets {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    password: Option<String>,
}

/// Why a run didn't happen or failed.
#[derive(Debug)]
pub enum EqslError {
    /// Something to tell the user: missing settings, eQSL refusing.
    Problem(String),
    Database(sqlx::Error),
}

impl From<sqlx::Error> for EqslError {
    fn from(e: sqlx::Error) -> Self {
        Self::Database(e)
    }
}

impl std::fmt::Display for EqslError {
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
    urls: EqslUrls,
    events: EventBus,
    /// Held while a download or upload runs.
    running: Mutex<()>,
    busy: AtomicBool,
    wake: Notify,
}

/// Handle to eQSL sync.
#[derive(Clone)]
pub struct Eqsl {
    inner: Arc<Inner>,
}

/// One QSO going to eQSL.
struct Outgoing {
    id: i64,
    record: String,
}

impl Eqsl {
    /// Builds the handle and starts the background schedule. Needs a running Tokio runtime.
    pub fn start(db: SqlitePool, key: MachineKey, urls: EqslUrls, events: EventBus) -> Self {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let http = reqwest::Client::builder()
            .user_agent(concat!("ShackSuite/", env!("CARGO_PKG_VERSION")))
            .timeout(TIMEOUT)
            .build()
            .expect("the HTTP client builds");
        let eqsl = Self {
            inner: Arc::new(Inner {
                db,
                key,
                http,
                urls,
                events: events.clone(),
                running: Mutex::default(),
                busy: AtomicBool::new(false),
                wake: Notify::new(),
            }),
        };
        tokio::spawn(background(eqsl.clone(), events));
        eqsl
    }

    /// Asks for an upload soon (after QSOs are logged).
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

    pub async fn settings(&self) -> Result<EqslSettings, sqlx::Error> {
        let (username, secrets) = self.secrets().await?;
        let row = sqlx::query("SELECT * FROM eqsl_settings WHERE id = 1")
            .fetch_one(&self.inner.db)
            .await?;
        Ok(EqslSettings {
            username,
            has_password: secrets.password.is_some(),
            qth_nickname: row.try_get("qth_nickname")?,
            upload_callsign: row.try_get("upload_callsign")?,
            upload_since: row.try_get("upload_since")?,
            auto_upload: row.try_get::<i64, _>("auto_upload")? != 0,
            auto_download: row.try_get::<i64, _>("auto_download")? != 0,
        })
    }

    pub async fn put_settings(&self, input: EqslSettingsInput) -> Result<EqslSettings, EqslError> {
        let input = input.validated().map_err(EqslError::Problem)?;
        let old = self.settings().await?;
        let (_, mut secrets) = self.secrets().await?;
        if let Some(new) = &input.password {
            secrets.password = (!new.is_empty()).then(|| new.clone());
        }
        if (input.auto_download || input.auto_upload) && secrets.password.is_none() {
            return Err(EqslError::Problem(
                "enter your eQSL password before switching upload or download on".into(),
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
        .bind(&input.username)
        .bind(sealed)
        .bind(i64::from(input.auto_upload || input.auto_download))
        .execute(&self.inner.db)
        .await?;
        // Switching upload on for the first time starts from today unless a date was given.
        let upload_since = match (&input.upload_since, input.auto_upload && !old.auto_upload) {
            (Some(d), _) => Some(d.clone()),
            (None, true) if old.upload_since.is_none() => Some(today(&self.inner.db).await?),
            _ => old.upload_since.clone(),
        };
        sqlx::query(
            "UPDATE eqsl_settings SET qth_nickname = ?, upload_callsign = ?, upload_since = ?, \
             auto_upload = ?, auto_download = ? WHERE id = 1",
        )
        .bind(&input.qth_nickname)
        .bind(&input.upload_callsign)
        .bind(&upload_since)
        .bind(i64::from(input.auto_upload))
        .bind(i64::from(input.auto_download))
        .execute(&self.inner.db)
        .await?;
        self.nudge();
        Ok(self.settings().await?)
    }

    /// The callsign uploads are limited to: the setting, else the eQSL username.
    fn upload_callsign(settings: &EqslSettings) -> String {
        if settings.upload_callsign.is_empty() {
            settings.username.clone()
        } else {
            settings.upload_callsign.clone()
        }
    }

    async fn pending(&self, settings: &EqslSettings) -> Result<i64, sqlx::Error> {
        let Some(since) = &settings.upload_since else {
            return Ok(0);
        };
        let call = Self::upload_callsign(settings);
        sqlx::query_scalar(concat!("SELECT COUNT(*) ", pending_from!()))
            .bind(since)
            .bind(&call)
            .bind(&call)
            .fetch_one(&self.inner.db)
            .await
    }

    /// How sync stands.
    pub async fn status(&self) -> Result<EqslStatus, sqlx::Error> {
        let settings = self.settings().await?;
        let row = sqlx::query(
            "SELECT received_since, last_download, last_upload, last_error \
             FROM eqsl_settings WHERE id = 1",
        )
        .fetch_one(&self.inner.db)
        .await?;
        let text = |name: &str| -> Option<String> { row.try_get(name).ok().flatten() };
        let (awaiting, confirmed): (i64, i64) = sqlx::query_as(
            "SELECT COALESCE(SUM(eqsl_qsl_sent = 'Y' AND COALESCE(eqsl_qsl_rcvd, '') NOT IN ('Y', 'V')), 0), \
                    COALESCE(SUM(eqsl_qsl_rcvd IN ('Y', 'V')), 0) FROM qsos",
        )
        .fetch_one(&self.inner.db)
        .await?;
        let failed = sqlx::query(
            "SELECT f.qso_id, f.error, f.at, q.callsign, q.qso_date, q.time_on \
             FROM sync_failures f JOIN qsos q ON q.id = f.qso_id \
             WHERE f.service = 'eqsl' ORDER BY f.at DESC LIMIT 200",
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
        Ok(EqslStatus {
            pending_upload: self.pending(&settings).await?,
            awaiting_confirmation: awaiting,
            confirmed,
            received_since: text("received_since"),
            last_download: text("last_download").and_then(|j| serde_json::from_str(&j).ok()),
            last_upload: text("last_upload").and_then(|j| serde_json::from_str(&j).ok()),
            failed,
            last_error: text("last_error"),
            busy: self.inner.busy.load(Ordering::Relaxed),
            settings,
        })
    }

    async fn record_error(&self, error: Option<&str>) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE eqsl_settings SET last_error = ? WHERE id = 1")
            .bind(error)
            .execute(&self.inner.db)
            .await?;
        Ok(())
    }

    /// Forgets which QSOs eQSL refused, so the next upload tries them again.
    pub async fn retry_failed(&self) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM sync_failures WHERE service = 'eqsl'")
            .execute(&self.inner.db)
            .await?;
        self.nudge();
        Ok(())
    }

    /// The username, password and QTH nickname, or what's missing.
    async fn login(&self) -> Result<(String, String, String), EqslError> {
        let (username, secrets) = self.secrets().await?;
        let settings = self.settings().await?;
        match secrets.password {
            Some(p) if !username.is_empty() => Ok((username, p, settings.qth_nickname)),
            _ => Err(EqslError::Problem(
                "enter your eQSL username and password in Settings first".into(),
            )),
        }
    }

    // -----------------------------------------------------------------------------------------
    // Talking to eQSL

    /// Sends a request, retrying while eQSL says it is busy, and returns the page.
    async fn send(
        &self,
        build: impl Fn() -> reqwest::RequestBuilder,
        limit: Duration,
    ) -> Result<(reqwest::Url, String), String> {
        let mut waits = self.inner.urls.busy_retries.iter();
        loop {
            let response = build()
                .timeout(limit)
                .send()
                .await
                .map_err(|e| format!("eQSL couldn't be reached: {}", describe(e)))?;
            let status = response.status();
            if matches!(status.as_u16(), 502..=504) {
                if let Some(wait) = waits.next() {
                    tokio::time::sleep(*wait).await;
                    continue;
                }
                return Err(format!(
                    "eQSL is busy or down for maintenance (HTTP {}). Nothing was changed; \
                     try again later",
                    status.as_u16()
                ));
            }
            if !status.is_success() {
                return Err(format!(
                    "eQSL couldn't be reached (HTTP {})",
                    status.as_u16()
                ));
            }
            let url = response.url().clone();
            let text = response
                .text()
                .await
                .map_err(|e| format!("eQSL's reply couldn't be read: {}", describe(e)))?;
            return Ok((url, text));
        }
    }

    /// Asks for the inbox and returns its ADIF text (empty when there's nothing).
    async fn inbox(&self, since: Option<&str>) -> Result<String, String> {
        let (username, password, nickname) = self.login().await.map_err(|e| e.to_string())?;
        let mut query: Vec<(&str, String)> = vec![
            ("UserName", username),
            ("Password", password),
            ("HamOnly", "Y".into()),
        ];
        if !nickname.is_empty() {
            query.push(("QTHNickname", nickname));
        }
        if let Some(s) = since {
            query.push(("RcvdSince", eqsl::rcvd_since(s)));
        }
        let (page_url, page) = self
            .send(
                || self.inner.http.get(&self.inner.urls.inbox).query(&query),
                DOWNLOAD_TIMEOUT,
            )
            .await?;
        let link = match eqsl::read_inbox_reply(&page) {
            InboxReply::Empty => return Ok(String::new()),
            InboxReply::Refused(why) => return Err(why),
            InboxReply::File(link) => link,
        };
        let file_url = page_url
            .join(&link)
            .map_err(|_| format!("eQSL's link to the file couldn't be read: {link}"))?;
        tokio::time::sleep(self.inner.urls.gap).await;
        let (_, text) = self
            .send(|| self.inner.http.get(file_url.clone()), DOWNLOAD_TIMEOUT)
            .await?;
        Ok(text)
    }

    /// Posts an ADIF file to eQSL and reads its answer.
    async fn post(&self, body: &str) -> Result<eqsl::UploadReply, String> {
        let (username, password, _) = self.login().await.map_err(|e| e.to_string())?;
        let boundary = format!("----ShackSuite{:016x}", rand_u64());
        let mut form = String::new();
        for (name, value) in [("EQSL_USER", &username), ("EQSL_PSWD", &password)] {
            form.push_str(&format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            ));
        }
        form.push_str(&format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"Filename\"; \
             filename=\"shacksuite.adi\"\r\nContent-Type: application/octet-stream\r\n\r\n\
             {body}\r\n--{boundary}--\r\n"
        ));
        let (_, page) = self
            .send(
                || {
                    self.inner
                        .http
                        .post(&self.inner.urls.upload)
                        .header(
                            reqwest::header::CONTENT_TYPE,
                            format!("multipart/form-data; boundary={boundary}"),
                        )
                        .body(form.clone())
                },
                TIMEOUT,
            )
            .await?;
        let reply = eqsl::read_upload_reply(&page);
        if let Some(e) = reply.error.clone()
            && e.to_ascii_lowercase().contains("for date")
        {
            // The account doesn't cover a QSO's date: that QSO is refused, the rest go on.
            let mut reply = reply;
            reply.refused.push(e);
            reply.error = None;
            if reply.total.is_none() {
                reply.total = Some(0);
            }
            return Ok(reply);
        }
        if let Some(e) = &reply.error {
            let lower = e.to_ascii_lowercase();
            return Err(
                if lower.contains("no match on eqsl_user") || lower.contains("pswd") {
                    "eQSL refused the username or password (check the QTH nickname too)".into()
                } else {
                    e.clone()
                },
            );
        }
        if reply.total.is_none() {
            let snippet: String = page.chars().take(200).collect();
            return Err(format!("eQSL's answer wasn't understood: {snippet}"));
        }
        Ok(reply)
    }

    // -----------------------------------------------------------------------------------------
    // Checking

    /// Checks the login by asking for the eQSLs received from now on (normally none).
    pub async fn test(&self) -> Result<EqslTestResult, sqlx::Error> {
        let mut result = EqslTestResult::default();
        let stamp = now_stamp(&self.inner.db).await?;
        match self.inbox(Some(&stamp)).await {
            Ok(_) => {
                result.login_ok = true;
                result.login_message = "eQSL accepted the username and password".into();
            }
            Err(e) => result.login_message = e,
        }
        Ok(result)
    }

    // -----------------------------------------------------------------------------------------
    // Download

    /// Downloads the eQSLs received since the last download (all of them with `full`) and
    /// marks the matching QSOs.
    pub async fn download(&self, full: bool) -> Result<QslDownloadReport, EqslError> {
        let _running = self.inner.running.lock().await;
        self.inner.busy.store(true, Ordering::Relaxed);
        let result = self.download_inner(full).await;
        self.inner.busy.store(false, Ordering::Relaxed);
        if let Err(e) = &result {
            self.record_error(Some(&e.to_string())).await?;
        }
        result
    }

    async fn download_inner(&self, full: bool) -> Result<QslDownloadReport, EqslError> {
        let since: Option<String> =
            sqlx::query_scalar("SELECT received_since FROM eqsl_settings WHERE id = 1")
                .fetch_one(&self.inner.db)
                .await?;
        // An hour's overlap: eQSL's clock and ours needn't agree, and matching twice is harmless.
        let started: String =
            sqlx::query_scalar("SELECT strftime('%Y-%m-%d %H:%M', 'now', '-1 hour')")
                .fetch_one(&self.inner.db)
                .await?;
        let text = self
            .inbox(since.as_deref().filter(|_| !full))
            .await
            .map_err(EqslError::Problem)?;
        let qsls: Vec<_> = if text.trim().is_empty() {
            Vec::new()
        } else {
            adif::parse(text.as_bytes())
                .map_err(|e| EqslError::Problem(format!("eQSL's file couldn't be read: {e}")))?
                .records
                .iter()
                .map(eqsl::inbox_qsl)
                .collect()
        };
        let mut report = apply_qsls(&self.inner.db, &qsls, &EQSL_COLUMNS).await?;
        report.at = now(&self.inner.db).await?;
        sqlx::query(
            "UPDATE eqsl_settings SET received_since = ?, last_download_at = ?, \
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

    /// Uploads the waiting QSOs.
    /// Uploads what is waiting: one pass of up to 2,000 QSOs, or with `whole` pass after pass
    /// until nothing is left.
    pub async fn upload(&self, whole: bool) -> Result<EqslUploadReport, EqslError> {
        let _running = self.inner.running.lock().await;
        self.inner.busy.store(true, Ordering::Relaxed);
        let mut total = EqslUploadReport::default();
        let result = loop {
            match self.upload_inner().await {
                Err(EqslError::Problem(p)) if total.marked_sent > 0 => {
                    break Err(EqslError::Problem(format!(
                        "{p} ({} QSOs were uploaded before this; the rest are still waiting)",
                        total.marked_sent
                    )));
                }
                Err(e) => break Err(e),
                Ok(r) => {
                    let done =
                        !whole || r.qsos < UPLOAD_MOST as u64 || r.marked_sent + r.rejected == 0;
                    total.qsos += r.qsos;
                    total.added += r.added;
                    total.duplicates += r.duplicates;
                    total.rejected += r.rejected;
                    total.marked_sent += r.marked_sent;
                    for w in r.warnings {
                        if total.warnings.len() < 50 && !total.warnings.contains(&w) {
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
            Err(e) => self.record_error(Some(&e.to_string())).await?,
            Ok(report) => {
                sqlx::query(
                    "UPDATE eqsl_settings SET last_upload_at = ?, last_upload = ?, \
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

    async fn upload_inner(&self) -> Result<EqslUploadReport, EqslError> {
        let settings = self.settings().await?;
        self.login().await?;
        let Some(since) = settings.upload_since.clone() else {
            return Err(EqslError::Problem(
                "set the date to upload from in Settings first".into(),
            ));
        };
        let call = Self::upload_callsign(&settings);
        let ids: Vec<i64> = sqlx::query_scalar(concat!(
            "SELECT q.id ",
            pending_from!(),
            " ORDER BY q.qso_date, q.time_on LIMIT ?"
        ))
        .bind(&since)
        .bind(&call)
        .bind(&call)
        .bind(UPLOAD_MOST)
        .fetch_all(&self.inner.db)
        .await?;
        let mut report = EqslUploadReport {
            qsos: ids.len() as u64,
            ..EqslUploadReport::default()
        };
        let mut outgoing = Vec::new();
        for id in &ids {
            if let Some(qso) = store::get_qso(&self.inner.db, *id).await? {
                outgoing.push(Outgoing {
                    id: *id,
                    record: upload_record(&qso, &settings.qth_nickname),
                });
            }
        }
        let header = adif::write_header(env!("CARGO_PKG_VERSION"), "");
        let mut first = true;
        for batch in outgoing.chunks(UPLOAD_BATCH as usize) {
            if !first {
                tokio::time::sleep(self.inner.urls.gap).await;
            }
            first = false;
            let mut file = header.clone();
            for o in batch {
                file.push_str(&o.record);
            }
            let reply = self.post(&file).await.map_err(EqslError::Problem)?;
            keep_warnings(&mut report, &reply);
            if reply.all_in() {
                report.added += reply.added.unwrap_or(0);
                report.duplicates += reply.duplicates;
                let ids: Vec<i64> = batch.iter().map(|o| o.id).collect();
                self.mark_sent(ids).await?;
                report.marked_sent += batch.len() as u64;
                continue;
            }
            // Something was refused: send the batch again one at a time to find which. Those
            // eQSL added the first time come back as duplicates now, so the first answer's
            // counts are the ones to keep.
            report.added += reply.added.unwrap_or(0);
            report.duplicates += reply.duplicates;
            for o in batch {
                tokio::time::sleep(self.inner.urls.gap).await;
                let one = self
                    .post(&format!("{header}{}", o.record))
                    .await
                    .map_err(EqslError::Problem)?;
                if one.all_in() {
                    self.mark_sent(vec![o.id]).await?;
                    report.marked_sent += 1;
                } else {
                    report.rejected += 1;
                    let why = one
                        .refused
                        .first()
                        .cloned()
                        .unwrap_or_else(|| "eQSL didn't add it".into());
                    self.record_failure(o.id, &why).await?;
                }
            }
        }
        summarise(&mut report);
        report.at = now(&self.inner.db).await?;
        Ok(report)
    }

    async fn mark_sent(&self, ids: Vec<i64>) -> Result<(), sqlx::Error> {
        let date = today(&self.inner.db).await?;
        let mut tx = self.inner.db.begin().await?;
        for id in ids {
            sqlx::query("UPDATE qsos SET eqsl_qsl_sent = 'Y', eqsl_sent_date = ? WHERE id = ?")
                .bind(&date)
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await
    }

    async fn record_failure(&self, id: i64, why: &str) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO sync_failures (service, qso_id, qso_updated_at, error, at) \
             SELECT 'eqsl', id, updated_at, ?, strftime('%Y-%m-%dT%H:%M:%SZ', 'now') \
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

/// What an upload did, in words.
fn summarise(report: &mut EqslUploadReport) {
    report.message = if report.qsos == 0 {
        "nothing to upload".into()
    } else {
        let mut parts = vec![format!("{} added", report.added)];
        if report.duplicates > 0 {
            parts.push(format!("{} already on eQSL", report.duplicates));
        }
        if report.rejected > 0 {
            parts.push(format!("{} refused", report.rejected));
        }
        parts.join(", ")
    };
}

fn keep_warnings(report: &mut EqslUploadReport, reply: &eqsl::UploadReply) {
    for w in reply.refused.iter().chain(&reply.cautions) {
        if report.warnings.len() < 50 && !report.warnings.contains(w) {
            report.warnings.push(w.clone());
        }
    }
}

/// One QSO as eQSL wants it: who, when, band and mode, the report sent, and how.
fn upload_record(qso: &shackcore::qso::Qso, nickname: &str) -> String {
    let d = &qso.data;
    let mut out = String::new();
    let mut field = |name: &str, value: Option<String>| {
        if let Some(v) = value.filter(|v| !v.is_empty()) {
            out.push_str(&format!("<{name}:{}>{v}", v.len()));
        }
    };
    field("CALL", d.callsign.clone());
    field("QSO_DATE", d.qso_date.as_ref().map(|s| s.replace('-', "")));
    field(
        "TIME_ON",
        d.time_on
            .as_ref()
            .map(|s| s.replace(':', "").chars().take(4).collect()),
    );
    field("BAND", d.band.clone());
    if d.band.as_deref().is_none_or(str::is_empty) {
        field("FREQ", d.freq.map(|f| format!("{f}")));
    }
    field("MODE", d.mode.clone());
    field("SUBMODE", d.submode.clone());
    field("RST_SENT", d.rst_sent.clone());
    field("PROP_MODE", d.propagation_mode.clone());
    field("SAT_NAME", d.sat_name.clone());
    field("APP_EQSL_QTH_NICKNAME", Some(nickname.to_owned()));
    out.push_str("<EOR>\n");
    out
}

fn rand_u64() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default(),
    );
    h.finish()
}

async fn today(db: &SqlitePool) -> Result<String, sqlx::Error> {
    sqlx::query_scalar("SELECT date('now')").fetch_one(db).await
}

async fn now(db: &SqlitePool) -> Result<String, sqlx::Error> {
    sqlx::query_scalar("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now')")
        .fetch_one(db)
        .await
}

async fn now_stamp(db: &SqlitePool) -> Result<String, sqlx::Error> {
    sqlx::query_scalar("SELECT strftime('%Y-%m-%d %H:%M', 'now')")
        .fetch_one(db)
        .await
}

/// Seconds since the last download, or `None` if there hasn't been one.
async fn since_download(db: &SqlitePool) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT CAST(strftime('%s', 'now') AS INTEGER) \
              - CAST(strftime('%s', last_download_at) AS INTEGER) \
         FROM eqsl_settings WHERE id = 1",
    )
    .fetch_one(db)
    .await
}

/// Uploads and downloads on their schedule while switched on.
async fn background(eqsl: Eqsl, events: EventBus) {
    let wake = eqsl.clone();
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
    tokio::time::sleep(Duration::from_secs(25)).await;
    loop {
        let nudged = tokio::select! {
            () = eqsl.inner.wake.notified() => true,
            () = tokio::time::sleep(UPLOAD_EVERY) => false,
        };
        if nudged {
            tokio::time::sleep(UPLOAD_SETTLE).await;
        }
        let Ok(settings) = eqsl.settings().await else {
            continue;
        };
        if settings.auto_upload
            && eqsl.pending(&settings).await.unwrap_or(0) > 0
            && let Err(e) = eqsl.upload(false).await
        {
            eprintln!("eQSL upload: {e}");
        }
        if settings.auto_download {
            let due = match since_download(&eqsl.inner.db).await {
                Ok(Some(secs)) => secs >= DOWNLOAD_EVERY.as_secs() as i64,
                Ok(None) => true,
                Err(_) => false,
            };
            if due && let Err(e) = eqsl.download(false).await {
                eprintln!("eQSL download: {e}");
            }
        }
    }
}

/// An HTTP error in words, without the URL (which holds the eQSL password) and with its
/// causes.
fn describe(error: reqwest::Error) -> String {
    let timed_out = error.is_timeout();
    let error = error.without_url();
    let mut text = error.to_string();
    let mut source = std::error::Error::source(&error);
    while let Some(cause) = source {
        let cause_text = cause.to_string();
        if !text.contains(&cause_text) {
            text.push_str(": ");
            text.push_str(&cause_text);
        }
        source = cause.source();
    }
    if timed_out {
        text.push_str(" (eQSL took too long; try again later)");
    }
    text
}
