//! ARRL Logbook of the World: downloading confirmations and uploading QSOs through TQSL.
//!
//! - **Settings:** the username and password (and an optional callsign-certificate password)
//!   are a `sync_credentials` row, sealed with the machine key as QRZ's are. Everything else
//!   is the `lotw_settings` row (migration 0015).
//! - **Download** asks `lotwreport.adi` for QSL records received since the last download
//!   (`APP_LoTW_LASTQSL`, saved after each run), with the other station's details. Each record
//!   is matched to a QSO already in the log as LoTW matches: same callsign, band and mode
//!   group, within 30 minutes. A match is marked `LOTW_QSL_RCVD = Y` with LoTW's date, marked
//!   uploaded if it wasn't, and gains the grid, state, county, IOTA, DXCC, continent and zones
//!   LoTW knows when the log has none. Nothing is ever added to the log, and nothing already
//!   there is replaced.
//! - **Upload** writes the waiting QSOs (`LOTW_QSL_SENT` not `Y` or `I`, on or after the
//!   upload start date, made as the upload callsign) to a temporary ADIF file and runs TQSL in
//!   batch mode to sign it with the chosen Station Location and upload it. When TQSL reports
//!   success (or that the QSOs were already there) they are marked sent.
//! - **In the background**, when switched on: upload a minute after QSOs are logged and every
//!   15 minutes if any are waiting; download every 3 hours.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use shackcore::adif;
use shackcore::lotw::{
    self, LotwQsl, LotwSettings, LotwSettingsInput, LotwStatus, LotwTestResult, LotwUploadReport,
    NewConfirmation, QslDownloadReport,
};
use shackcore::spot::ModeGroup;
use sqlx::{Row, SqlitePool};
use tokio::sync::{Mutex, Notify};

use crate::events::{EventBus, ServerEvent};
use crate::secrets::MachineKey;
use crate::store;

const SERVICE: &str = "lotw";
const TIMEOUT: Duration = Duration::from_secs(120);
/// How long a confirmation download may take. LoTW builds the report as it sends it, and the
/// first download of a big log can take several minutes.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(15 * 60);
/// How long TQSL may take to sign and upload.
const TQSL_TIMEOUT: Duration = Duration::from_secs(15 * 60);
const DOWNLOAD_EVERY: Duration = Duration::from_secs(3 * 60 * 60);
const UPLOAD_EVERY: Duration = Duration::from_secs(15 * 60);
/// After a QSO is logged, upload waits this long, so a burst goes up together.
const UPLOAD_SETTLE: Duration = Duration::from_secs(60);
/// The most QSOs one upload signs.
const UPLOAD_BATCH: i64 = 2000;

/// The QSOs waiting for upload, after `FROM`: binds the start date, then the callsign twice.
macro_rules! pending_from {
    () => {
        "FROM qsos WHERE COALESCE(lotw_qsl_sent, '') NOT IN ('Y', 'I') \
         AND qso_date >= ? \
         AND (? = '' OR station_callsign IS NULL OR station_callsign = '' \
              OR UPPER(station_callsign) = ?)"
    };
}

/// Where LoTW's report service is, and how long to wait before asking again when it says it
/// is busy. Tests point it at a stand-in and shorten the waits.
#[derive(Debug, Clone)]
pub struct LotwUrls {
    pub report: String,
    /// The waits before each retry after a 502, 503 or 504; one retry per entry.
    pub busy_retries: Vec<Duration>,
}

impl Default for LotwUrls {
    fn default() -> Self {
        Self {
            report: "https://lotw.arrl.org/lotwuser/lotwreport.adi".into(),
            busy_retries: vec![Duration::from_secs(10), Duration::from_secs(30)],
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Secrets {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    certificate_password: Option<String>,
}

/// Why a run didn't happen or failed.
#[derive(Debug)]
pub enum LotwError {
    /// Something to tell the user: missing settings, LoTW refusing, TQSL failing.
    Problem(String),
    Database(sqlx::Error),
}

impl From<sqlx::Error> for LotwError {
    fn from(e: sqlx::Error) -> Self {
        Self::Database(e)
    }
}

impl std::fmt::Display for LotwError {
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
    urls: LotwUrls,
    events: EventBus,
    /// Held while a download or upload runs.
    running: Mutex<()>,
    busy: AtomicBool,
    wake: Notify,
}

/// Handle to LoTW sync.
#[derive(Clone)]
pub struct Lotw {
    inner: Arc<Inner>,
}

impl Lotw {
    /// Builds the handle and starts the background schedule. Needs a running Tokio runtime.
    pub fn start(db: SqlitePool, key: MachineKey, urls: LotwUrls, events: EventBus) -> Self {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let http = reqwest::Client::builder()
            .user_agent(concat!("ShackSuite/", env!("CARGO_PKG_VERSION")))
            .timeout(TIMEOUT)
            .build()
            .expect("the HTTP client builds");
        let lotw = Self {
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
        tokio::spawn(background(lotw.clone(), events));
        lotw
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

    pub async fn settings(&self) -> Result<LotwSettings, sqlx::Error> {
        let (username, secrets) = self.secrets().await?;
        let row = sqlx::query("SELECT * FROM lotw_settings WHERE id = 1")
            .fetch_one(&self.inner.db)
            .await?;
        Ok(LotwSettings {
            username,
            has_password: secrets.password.is_some(),
            has_certificate_password: secrets.certificate_password.is_some(),
            tqsl_path: row.try_get("tqsl_path")?,
            station_location: row.try_get("station_location")?,
            upload_callsign: row.try_get("upload_callsign")?,
            upload_since: row.try_get("upload_since")?,
            auto_upload: row.try_get::<i64, _>("auto_upload")? != 0,
            auto_download: row.try_get::<i64, _>("auto_download")? != 0,
        })
    }

    pub async fn put_settings(&self, input: LotwSettingsInput) -> Result<LotwSettings, LotwError> {
        let input = input.validated().map_err(LotwError::Problem)?;
        let old = self.settings().await?;
        let (_, mut secrets) = self.secrets().await?;
        let replace = |current: &mut Option<String>, new: &Option<String>| {
            if let Some(new) = new {
                *current = (!new.is_empty()).then(|| new.clone());
            }
        };
        replace(&mut secrets.password, &input.password);
        replace(
            &mut secrets.certificate_password,
            &input.certificate_password,
        );
        if input.auto_download && secrets.password.is_none() {
            return Err(LotwError::Problem(
                "enter your LoTW password before switching download on".into(),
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
            "UPDATE lotw_settings SET tqsl_path = ?, station_location = ?, upload_callsign = ?, \
             upload_since = ?, auto_upload = ?, auto_download = ? WHERE id = 1",
        )
        .bind(&input.tqsl_path)
        .bind(&input.station_location)
        .bind(&input.upload_callsign)
        .bind(&upload_since)
        .bind(i64::from(input.auto_upload))
        .bind(i64::from(input.auto_download))
        .execute(&self.inner.db)
        .await?;
        self.nudge();
        Ok(self.settings().await?)
    }

    /// The callsign uploads are limited to: the setting, else the station callsign.
    async fn upload_callsign(&self, settings: &LotwSettings) -> Result<String, sqlx::Error> {
        if !settings.upload_callsign.is_empty() {
            return Ok(settings.upload_callsign.clone());
        }
        let station: Option<String> =
            sqlx::query_scalar("SELECT callsign FROM station_settings WHERE id = 1")
                .fetch_optional(&self.inner.db)
                .await?;
        Ok(station.unwrap_or_default().trim().to_ascii_uppercase())
    }

    async fn pending(&self, settings: &LotwSettings) -> Result<i64, sqlx::Error> {
        let Some(since) = &settings.upload_since else {
            return Ok(0);
        };
        let call = self.upload_callsign(settings).await?;
        sqlx::query_scalar(concat!("SELECT COUNT(*) ", pending_from!()))
            .bind(since)
            .bind(&call)
            .bind(&call)
            .fetch_one(&self.inner.db)
            .await
    }

    /// How sync stands.
    pub async fn status(&self) -> Result<LotwStatus, sqlx::Error> {
        let settings = self.settings().await?;
        let row = sqlx::query(
            "SELECT last_qsl, last_download, last_upload, last_error FROM lotw_settings WHERE id = 1",
        )
        .fetch_one(&self.inner.db)
        .await?;
        let json = |name: &str| -> Option<String> { row.try_get(name).ok().flatten() };
        let (awaiting, confirmed): (i64, i64) = sqlx::query_as(
            "SELECT COALESCE(SUM(lotw_qsl_sent = 'Y' AND COALESCE(lotw_qsl_rcvd, '') NOT IN ('Y', 'V')), 0), \
                    COALESCE(SUM(lotw_qsl_rcvd IN ('Y', 'V')), 0) FROM qsos",
        )
        .fetch_one(&self.inner.db)
        .await?;
        Ok(LotwStatus {
            tqsl: find_tqsl(&settings.tqsl_path).map(|p| p.display().to_string()),
            pending_upload: self.pending(&settings).await?,
            awaiting_confirmation: awaiting,
            confirmed,
            last_qsl: json("last_qsl"),
            last_download: json("last_download").and_then(|j| serde_json::from_str(&j).ok()),
            last_upload: json("last_upload").and_then(|j| serde_json::from_str(&j).ok()),
            last_error: json("last_error"),
            busy: self.inner.busy.load(Ordering::Relaxed),
            settings,
        })
    }

    async fn record_error(&self, error: Option<&str>) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE lotw_settings SET last_error = ? WHERE id = 1")
            .bind(error)
            .execute(&self.inner.db)
            .await?;
        Ok(())
    }

    // -----------------------------------------------------------------------------------------
    // Checking

    /// Checks the login (a query that returns no records) and that TQSL runs.
    pub async fn test(&self) -> Result<LotwTestResult, sqlx::Error> {
        let settings = self.settings().await?;
        let (username, secrets) = self.secrets().await?;
        let mut result = LotwTestResult::default();
        match secrets.password {
            None => result.login_message = "No LoTW password is stored".into(),
            Some(password) => {
                match self
                    .fetch(
                        &[("login", username.as_str()), ("password", &password)],
                        TIMEOUT,
                    )
                    .await
                {
                    Ok(_) => {
                        result.login_ok = true;
                        result.login_message = "LoTW accepted the username and password".into();
                    }
                    Err(e) => result.login_message = e,
                }
            }
        }
        match find_tqsl(&settings.tqsl_path) {
            None => {
                result.tqsl_message =
                    "TQSL wasn't found: install it from ARRL, or enter where tqsl.exe is".into();
            }
            Some(path) => {
                match run_tqsl(&path, &["-v".to_owned()], Duration::from_secs(30)).await {
                    Ok((_, lines)) => {
                        result.tqsl_version = lines.iter().find(|l| !l.trim().is_empty()).cloned();
                        result.tqsl_message = format!("TQSL found at {}", path.display());
                    }
                    Err(e) => {
                        result.tqsl_message = format!("TQSL at {} didn't run: {e}", path.display())
                    }
                }
            }
        }
        Ok(result)
    }

    async fn fetch(&self, query: &[(&str, &str)], limit: Duration) -> Result<String, String> {
        let mut waits = self.inner.urls.busy_retries.iter();
        let response = loop {
            let response = self
                .inner
                .http
                .get(&self.inner.urls.report)
                .query(query)
                .timeout(limit)
                .send()
                .await
                .map_err(|e| format!("LoTW couldn't be reached: {}", describe(e)))?;
            let status = response.status();
            if is_busy(status) {
                if let Some(wait) = waits.next() {
                    tokio::time::sleep(*wait).await;
                    continue;
                }
                return Err(format!(
                    "LoTW is busy or down for maintenance (HTTP {}). Nothing was changed; \
                     try again later",
                    status.as_u16()
                ));
            }
            if !status.is_success() {
                return Err(format!(
                    "LoTW couldn't be reached (HTTP {})",
                    status.as_u16()
                ));
            }
            break response;
        };
        let text = response
            .text()
            .await
            .map_err(|e| format!("LoTW's reply couldn't be read: {}", describe(e)))?;
        lotw::check_report(&text)?;
        Ok(text)
    }

    // -----------------------------------------------------------------------------------------
    // Download

    /// Downloads confirmations received since the last download (all of them with `full`)
    /// and marks the matching QSOs.
    pub async fn download(&self, full: bool) -> Result<QslDownloadReport, LotwError> {
        let _running = self.inner.running.lock().await;
        self.inner.busy.store(true, Ordering::Relaxed);
        let result = self.download_inner(full).await;
        self.inner.busy.store(false, Ordering::Relaxed);
        if let Err(e) = &result {
            self.record_error(Some(&e.to_string())).await?;
        }
        result
    }

    async fn download_inner(&self, full: bool) -> Result<QslDownloadReport, LotwError> {
        let (username, secrets) = self.secrets().await?;
        let Some(password) = secrets.password.filter(|_| !username.is_empty()) else {
            return Err(LotwError::Problem(
                "enter your LoTW username and password in Settings first".into(),
            ));
        };
        let last: Option<String> =
            sqlx::query_scalar("SELECT last_qsl FROM lotw_settings WHERE id = 1")
                .fetch_one(&self.inner.db)
                .await?;
        let since = last
            .filter(|_| !full)
            .unwrap_or_else(|| "1945-01-01".to_owned());
        let text = self
            .fetch(
                &[
                    ("login", username.as_str()),
                    ("password", password.as_str()),
                    ("qso_query", "1"),
                    ("qso_qsl", "yes"),
                    ("qso_qsldetail", "yes"),
                    ("qso_withown", "yes"),
                    ("qso_qslsince", since.as_str()),
                ],
                DOWNLOAD_TIMEOUT,
            )
            .await
            .map_err(LotwError::Problem)?;
        let mut report = apply_confirmations(&self.inner.db, &text).await?;
        report.at = now(&self.inner.db).await?;
        let next = lotw::header_field(&text, "APP_LoTW_LASTQSL");
        sqlx::query(
            "UPDATE lotw_settings SET last_qsl = COALESCE(?, last_qsl), \
             last_download_at = ?, last_download = ?, last_error = NULL WHERE id = 1",
        )
        .bind(next)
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

    /// Signs and uploads the waiting QSOs with TQSL.
    pub async fn upload(&self) -> Result<LotwUploadReport, LotwError> {
        let _running = self.inner.running.lock().await;
        self.inner.busy.store(true, Ordering::Relaxed);
        let result = self.upload_inner().await;
        self.inner.busy.store(false, Ordering::Relaxed);
        match &result {
            Err(e) => self.record_error(Some(&e.to_string())).await?,
            Ok(report) => {
                sqlx::query(
                    "UPDATE lotw_settings SET last_upload_at = ?, last_upload = ?, \
                     last_error = ? WHERE id = 1",
                )
                .bind(&report.at)
                .bind(serde_json::to_string(report).ok())
                .bind(
                    report
                        .exit_code
                        .filter(|c| !lotw::tqsl_outcome(*c).0)
                        .map(|_| report.message.clone()),
                )
                .execute(&self.inner.db)
                .await?;
            }
        }
        result
    }

    async fn upload_inner(&self) -> Result<LotwUploadReport, LotwError> {
        let settings = self.settings().await?;
        if settings.station_location.is_empty() {
            return Err(LotwError::Problem(
                "choose the TQSL Station Location to sign with in Settings first".into(),
            ));
        }
        let Some(since) = settings.upload_since.clone() else {
            return Err(LotwError::Problem(
                "set the date to upload from in Settings first".into(),
            ));
        };
        let tqsl = find_tqsl(&settings.tqsl_path).ok_or_else(|| {
            LotwError::Problem(
                "TQSL wasn't found: install it from ARRL, or enter where it is in Settings".into(),
            )
        })?;
        let call = self.upload_callsign(&settings).await?;
        let ids: Vec<i64> = sqlx::query_scalar(concat!(
            "SELECT id ",
            pending_from!(),
            " ORDER BY qso_date, time_on LIMIT ?"
        ))
        .bind(&since)
        .bind(&call)
        .bind(&call)
        .bind(UPLOAD_BATCH)
        .fetch_all(&self.inner.db)
        .await?;
        let mut report = LotwUploadReport {
            qsos: ids.len() as u64,
            ..LotwUploadReport::default()
        };
        if ids.is_empty() {
            report.message = "nothing to upload".into();
            report.at = now(&self.inner.db).await?;
            return Ok(report);
        }
        let mut file = adif::write_header(env!("CARGO_PKG_VERSION"), "");
        for id in &ids {
            if let Some(qso) = store::get_qso(&self.inner.db, *id).await? {
                file.push_str(&upload_record(&qso));
            }
        }
        let path = std::env::temp_dir().join(format!(
            "shacksuite-lotw-{}-{}.adi",
            std::process::id(),
            ids[0]
        ));
        tokio::fs::write(&path, file)
            .await
            .map_err(|e| LotwError::Problem(format!("couldn't write the upload file: {e}")))?;
        let (_, secrets) = self.secrets().await?;
        let mut args = vec![
            "-x".to_owned(),
            "-d".to_owned(),
            "-u".to_owned(),
            "-a".to_owned(),
            "compliant".to_owned(),
            "-l".to_owned(),
            settings.station_location.clone(),
        ];
        if let Some(p) = &secrets.certificate_password {
            args.push("-p".to_owned());
            args.push(p.clone());
        }
        args.push(path.display().to_string());
        let ran = run_tqsl(&tqsl, &args, TQSL_TIMEOUT).await;
        let _ = tokio::fs::remove_file(&path).await;
        let (code, lines) = ran.map_err(|e| LotwError::Problem(format!("TQSL didn't run: {e}")))?;
        report.exit_code = Some(code);
        report.tqsl_output = lines.iter().rev().take(12).rev().cloned().collect();
        let (ok, meaning) = lotw::tqsl_outcome(code);
        report.message = meaning.to_owned();
        if ok {
            let date = today(&self.inner.db).await?;
            let mut tx = self.inner.db.begin().await?;
            for id in &ids {
                sqlx::query("UPDATE qsos SET lotw_qsl_sent = 'Y', lotw_sent_date = ? WHERE id = ?")
                    .bind(&date)
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
            }
            tx.commit().await?;
            report.marked_sent = ids.len() as u64;
            self.inner.events.publish(ServerEvent::LogChanged);
        }
        report.at = now(&self.inner.db).await?;
        Ok(report)
    }
}

/// One QSO as TQSL needs it: the QSO's identity, frequency and satellite details only, so
/// fields TQSL would check against the Station Location (grid, state...) can't clash.
fn upload_record(qso: &shackcore::qso::Qso) -> String {
    let d = &qso.data;
    let mut out = String::new();
    let mut field = |name: &str, value: Option<String>| {
        if let Some(v) = value.filter(|v| !v.is_empty()) {
            out.push_str(&format!("<{name}:{}>{v}", v.len()));
        }
    };
    field("CALL", d.callsign.clone());
    field("BAND", d.band.clone());
    field("FREQ", d.freq.map(|f| format!("{f}")));
    field("MODE", d.mode.clone());
    field("SUBMODE", d.submode.clone());
    field("QSO_DATE", d.qso_date.as_ref().map(|s| s.replace('-', "")));
    field(
        "TIME_ON",
        d.time_on
            .as_ref()
            .map(|s| s.replace(':', "").chars().take(6).collect()),
    );
    field("PROP_MODE", d.propagation_mode.clone());
    field("SAT_NAME", d.sat_name.clone());
    out.push_str("<EOR>\n");
    out
}

/// The columns a confirmation service fills in.
pub struct QslColumns {
    /// `Y` when confirmed.
    pub rcvd: &'static str,
    pub rcvd_date: &'static str,
    /// Set to `Y` too: a confirmation on LoTW means the QSO was plainly uploaded there. An
    /// eQSL received says nothing about whether one was sent.
    pub mark_sent: Option<&'static str>,
    /// For a service with no ADIF columns (Club Log), the extra fields that hold `Y` and the
    /// date instead; `rcvd` and `rcvd_date` are then unused.
    pub extra: Option<(&'static str, &'static str)>,
}

pub const LOTW_COLUMNS: QslColumns = QslColumns {
    rcvd: "lotw_qsl_rcvd",
    rcvd_date: "lotw_rcvd_date",
    mark_sent: Some("lotw_qsl_sent"),
    extra: None,
};

/// Marks QSOs confirmed from a LoTW report. Only QSOs already in the log change.
pub async fn apply_confirmations(
    db: &SqlitePool,
    text: &str,
) -> Result<QslDownloadReport, LotwError> {
    let parsed = adif::parse(text.as_bytes()).map_err(LotwError::Problem)?;
    let qsls: Vec<Option<LotwQsl>> = parsed.records.iter().map(LotwQsl::from_record).collect();
    Ok(apply_qsls(db, &qsls, &LOTW_COLUMNS).await?)
}

/// Marks QSOs confirmed from QSL records (`None` for one that couldn't be read): matched as
/// LoTW matches, by callsign, band and mode group within 30 minutes. Only QSOs already in the
/// log change, and only details the log lacks are added.
pub async fn apply_qsls(
    db: &SqlitePool,
    qsls: &[Option<LotwQsl>],
    columns: &QslColumns,
) -> Result<QslDownloadReport, sqlx::Error> {
    let mut report = QslDownloadReport::default();
    let mut tx = db.begin().await?;
    let mut claimed = std::collections::HashSet::new();
    let today: String = sqlx::query_scalar("SELECT date('now')")
        .fetch_one(&mut *tx)
        .await?;
    let had_rcvd = match columns.extra {
        Some((key, _)) => format!("json_extract(extra_fields, '$.{key}')"),
        None => columns.rcvd.to_owned(),
    };
    let select = format!(
        "SELECT id, mode, submode, station_callsign, {} AS had_rcvd, \
                grid, state, county, iota, dxcc, continent, extra_fields, \
                callsign, qso_date, band, country, \
                ABS(CAST(strftime('%s', qso_date || ' ' || time_on) AS INTEGER) \
                    - CAST(strftime('%s', ?2 || ' ' || ?3) AS INTEGER)) AS apart \
         FROM qsos WHERE UPPER(callsign) = ?1 \
           AND (band IS NULL OR ?4 IS NULL OR LOWER(band) = ?4) \
           AND ABS(CAST(strftime('%s', qso_date || ' ' || time_on) AS INTEGER) \
                   - CAST(strftime('%s', ?2 || ' ' || ?3) AS INTEGER)) <= ?5 \
         ORDER BY apart, id LIMIT 20",
        had_rcvd
    );
    for qsl in qsls {
        report.records += 1;
        let Some(qsl) = qsl else {
            report.invalid += 1;
            continue;
        };
        if !qsl.confirmed {
            continue;
        }
        let candidates = sqlx::query(sqlx::AssertSqlSafe(select.as_str()))
            .bind(&qsl.call)
            .bind(&qsl.date)
            .bind(&qsl.time)
            .bind(&qsl.band)
            .bind(lotw::MATCH_MINUTES * 60)
            .fetch_all(&mut *tx)
            .await?;
        let group = qsl.mode_group();
        let found = candidates.into_iter().find(|r| {
            let id: i64 = r.try_get("id").unwrap_or_default();
            let mode: String = r.try_get("mode").unwrap_or_default();
            let submode: Option<String> = r.try_get("submode").unwrap_or_default();
            let station: Option<String> = r.try_get("station_callsign").unwrap_or_default();
            let same_group = ModeGroup::of(&mode) == group
                || submode.is_some_and(|s| ModeGroup::of(&s) == group);
            let same_station = match (&station, &qsl.station_callsign) {
                (Some(a), Some(b)) if !a.trim().is_empty() => a.trim().eq_ignore_ascii_case(b),
                _ => true,
            };
            same_group && same_station && !claimed.contains(&id)
        });
        let Some(row) = found else {
            report.not_in_log += 1;
            let line = format!(
                "{} {} {} {} {}",
                qsl.call,
                qsl.band.as_deref().unwrap_or("?"),
                qsl.mode,
                qsl.date,
                &qsl.time[..5]
            );
            if report.unmatched.len() < 50 && !report.unmatched.contains(&line) {
                report.unmatched.push(line);
            }
            continue;
        };
        let id: i64 = row.try_get("id")?;
        claimed.insert(id);
        let had: Option<String> = row.try_get("had_rcvd")?;
        let already = had.as_deref().is_some_and(|v| v == "Y" || v == "V");

        // Details LoTW knows, where the log has none.
        let blank = |name: &str| -> bool {
            row.try_get::<Option<String>, _>(name)
                .ok()
                .flatten()
                .is_none_or(|v| v.trim().is_empty())
        };
        let mut sets: Vec<(String, Option<String>)> = Vec::new();
        for (column, value) in [
            ("grid", qsl.grid.clone()),
            ("state", qsl.state.clone()),
            ("county", qsl.county.clone()),
            ("iota", qsl.iota.clone()),
            ("continent", qsl.continent.clone()),
        ] {
            if value.is_some() && blank(column) {
                sets.push((column.to_owned(), value));
            }
        }
        let dxcc_blank = row.try_get::<Option<i64>, _>("dxcc")?.is_none();
        let extra: Option<String> = row.try_get("extra_fields")?;
        let mut extra: serde_json::Map<String, serde_json::Value> = extra
            .and_then(|e| serde_json::from_str(&e).ok())
            .unwrap_or_default();
        let mut extra_changed = false;
        for (name, value) in [
            ("CQZ", &qsl.cq_zone),
            ("ITUZ", &qsl.itu_zone),
            ("CREDIT_GRANTED", &qsl.credit_granted),
        ] {
            if let Some(v) = value
                && !extra.contains_key(name)
            {
                extra.insert(name.to_owned(), serde_json::Value::String(v.clone()));
                extra_changed = true;
            }
        }
        let details = !sets.is_empty() || (dxcc_blank && qsl.dxcc.is_some()) || extra_changed;

        let mut q = match columns.extra {
            Some((key, date_key)) => {
                if !already {
                    extra.insert(key.to_owned(), "Y".into());
                    extra.insert(
                        date_key.to_owned(),
                        qsl.qsl_date.clone().unwrap_or_else(|| today.clone()).into(),
                    );
                    extra_changed = true;
                }
                sqlx::QueryBuilder::new("UPDATE qsos SET id = id")
            }
            None => {
                let mut q =
                    sqlx::QueryBuilder::new(format!("UPDATE qsos SET {} = 'Y'", columns.rcvd));
                q.push(format!(", {0} = COALESCE(", columns.rcvd_date))
                    .push_bind(qsl.qsl_date.clone())
                    .push(format!(", {}, date('now'))", columns.rcvd_date));
                q
            }
        };
        if let Some(sent) = columns.mark_sent {
            q.push(format!(", {sent} = 'Y'"));
        }
        for (column, value) in &sets {
            q.push(format!(", {column} = ")).push_bind(value.clone());
        }
        if dxcc_blank && let Some(d) = qsl.dxcc {
            q.push(", dxcc = ").push_bind(d);
        }
        if extra_changed {
            q.push(", extra_fields = ")
                .push_bind(serde_json::Value::Object(extra).to_string());
        }
        q.push(" WHERE id = ").push_bind(id);
        if already && !details {
            report.already += 1;
            continue;
        }
        q.build().execute(&mut *tx).await?;
        if details {
            report.details_added += 1;
        }
        if already {
            report.already += 1;
        } else {
            report.confirmed += 1;
            if report.new.len() < 200 {
                report.new.push(NewConfirmation {
                    id,
                    callsign: row.try_get("callsign")?,
                    qso_date: row.try_get("qso_date")?,
                    band: row.try_get("band")?,
                    mode: row.try_get("mode")?,
                    country: row.try_get("country")?,
                });
            }
        }
    }
    tx.commit().await?;
    report.new.sort_by(|a, b| b.qso_date.cmp(&a.qso_date));
    Ok(report)
}

/// The TQSL to run: the configured path if it exists, else the usual install places, else
/// (on Windows) where the registry says it is installed.
pub fn find_tqsl(configured: &str) -> Option<PathBuf> {
    let configured = configured.trim().trim_matches('"');
    if !configured.is_empty() {
        let p = PathBuf::from(configured);
        return p.is_file().then_some(p);
    }
    if let Some(p) = lotw::tqsl_candidates().into_iter().find(|p| p.is_file()) {
        return Some(p);
    }
    registry_tqsl()
}

#[cfg(windows)]
fn registry_tqsl() -> Option<PathBuf> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    for key in [
        r"HKLM\Software\TrustedQSL",
        r"HKLM\Software\WOW6432Node\TrustedQSL",
    ] {
        let out = std::process::Command::new("reg")
            .args(["query", key, "/v", "InstallPath"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.lines() {
            if let Some(i) = line.find("REG_SZ") {
                let dir = line[i + 6..].trim();
                let p = Path::new(dir).join("tqsl.exe");
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

#[cfg(not(windows))]
fn registry_tqsl() -> Option<PathBuf> {
    None
}

/// Runs TQSL and returns its exit code and what it wrote (stderr then stdout), line by line.
async fn run_tqsl(
    path: &Path,
    args: &[String],
    timeout: Duration,
) -> Result<(i32, Vec<String>), String> {
    let mut command = tokio::process::Command::new(path);
    command
        .args(args)
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = tokio::time::timeout(timeout, command.output())
        .await
        .map_err(|_| "TQSL took too long and was stopped".to_owned())?
        .map_err(|e| e.to_string())?;
    let mut lines: Vec<String> = String::from_utf8_lossy(&output.stderr)
        .lines()
        .chain(String::from_utf8_lossy(&output.stdout).lines())
        .map(|l| l.trim_end().to_owned())
        .filter(|l| !l.is_empty())
        .collect();
    // Never echo the certificate password back.
    if let Some(i) = args.iter().position(|a| a == "-p")
        && let Some(secret) = args.get(i + 1)
    {
        for l in &mut lines {
            *l = l.replace(secret.as_str(), "•••");
        }
    }
    Ok((output.status.code().unwrap_or(-1), lines))
}

async fn today(db: &SqlitePool) -> Result<String, sqlx::Error> {
    sqlx::query_scalar("SELECT date('now')").fetch_one(db).await
}

async fn now(db: &SqlitePool) -> Result<String, sqlx::Error> {
    sqlx::query_scalar("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now')")
        .fetch_one(db)
        .await
}

/// Seconds since an ISO timestamp, or `None` if there isn't one.
async fn age(db: &SqlitePool, column: &str) -> Result<Option<i64>, sqlx::Error> {
    let sql = format!(
        "SELECT CAST(strftime('%s', 'now') AS INTEGER) - CAST(strftime('%s', {column}) AS INTEGER) \
         FROM lotw_settings WHERE id = 1"
    );
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_one(db)
        .await
}

/// Uploads and downloads on their schedule while switched on.
async fn background(lotw: Lotw, events: EventBus) {
    // Hear about QSOs logged by other programs too.
    let wake = lotw.clone();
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
    // Give the server a moment to start before the first check.
    tokio::time::sleep(Duration::from_secs(20)).await;
    loop {
        let nudged = tokio::select! {
            () = lotw.inner.wake.notified() => true,
            () = tokio::time::sleep(UPLOAD_EVERY) => false,
        };
        if nudged {
            tokio::time::sleep(UPLOAD_SETTLE).await;
        }
        let Ok(settings) = lotw.settings().await else {
            continue;
        };
        if settings.auto_upload
            && lotw.pending(&settings).await.unwrap_or(0) > 0
            && let Err(e) = lotw.upload().await
        {
            eprintln!("LoTW upload: {e}");
        }
        if settings.auto_download {
            let due = match age(&lotw.inner.db, "last_download_at").await {
                Ok(Some(secs)) => secs >= DOWNLOAD_EVERY.as_secs() as i64,
                Ok(None) => true,
                Err(_) => false,
            };
            if due && let Err(e) = lotw.download(false).await {
                eprintln!("LoTW download: {e}");
            }
        }
    }
}

/// LoTW answers 503 when it is overloaded or down for maintenance; a proxy in front of it
/// may answer 502 or 504.
fn is_busy(status: reqwest::StatusCode) -> bool {
    matches!(status.as_u16(), 502..=504)
}

/// An HTTP error in words, without the URL (which holds the LoTW password) and with its
/// causes, so "error decoding response body" says why.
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
        text.push_str(" (LoTW took too long; try again later)");
    }
    text
}
