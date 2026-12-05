//! Background QRZ.com work: looking up stations heard or spotted, fixing the countries of
//! QSOs completed by older lookups, and downloading confirmations from the QRZ logbook.
//!
//! All lookups go through one worker that makes at most one request to QRZ a second, taking
//! automatic lookups (a station on the air now) before the country fix. A saved answer that
//! is still fresh doesn't count, so re-running the fix over callsigns already looked up is
//! quick. Confirmations are fetched in pages of 250 through the Logbook API.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use shackcore::qrz::{
    self, AutoLookupStatus, ConfirmationsStatus, CountryChange, CountryFixStatus, QrzAutomation,
    QrzJobsStatus,
};
use sqlx::{Row, SqlitePool};
use tokio::sync::{Notify, mpsc};

use crate::events::{EventBus, ServerEvent};
use crate::qrz::{LookupError, Qrz};
use crate::store;

/// The longest gap between two requests to QRZ from this worker.
const PACE: Duration = Duration::from_secs(1);
/// Callsigns waiting for an automatic lookup; more than this and the oldest are dropped.
const QUEUE_MAX: usize = 300;
/// A callsign looked up automatically isn't tried again within this time.
const RETRY_AFTER: Duration = Duration::from_secs(24 * 60 * 60);
/// How many country changes are kept for the report.
const CHANGES_KEPT: usize = 500;
/// Failures in a row that stop the country fix.
const FAILURES_TO_STOP: u32 = 5;
/// How often confirmations are downloaded when that is switched on.
const CONFIRM_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// The first automatic download waits this long after the server starts.
const CONFIRM_FIRST: Duration = Duration::from_secs(90);
/// Records per page of a confirmations download.
const PAGE: u64 = 250;

#[derive(Default)]
struct State {
    automation: QrzAutomation,
    queue: VecDeque<String>,
    queued: HashSet<String>,
    tried: HashMap<String, Instant>,
    auto: AutoLookupStatus,
    fix: CountryFixStatus,
    fix_calls: VecDeque<String>,
    fix_cancel: bool,
    fix_failures: u32,
    confirmations: ConfirmationsStatus,
}

struct Inner {
    qrz: Qrz,
    db: SqlitePool,
    events: EventBus,
    state: Mutex<State>,
    wake: Notify,
    confirm_now: Notify,
}

/// Handle to the background QRZ work.
#[derive(Clone)]
pub struct QrzJobs {
    inner: Arc<Inner>,
}

enum Work {
    Auto(String),
    Fix(String),
}

impl QrzJobs {
    /// Starts the worker. `wanted` brings callsigns the DXCC code would like to know more
    /// about (see [`crate::dxcc::Dxcc::want_lookups`]).
    pub fn start(
        qrz: Qrz,
        db: SqlitePool,
        events: EventBus,
        mut wanted: mpsc::UnboundedReceiver<String>,
    ) -> Self {
        let jobs = Self {
            inner: Arc::new(Inner {
                qrz,
                db,
                events,
                state: Mutex::default(),
                wake: Notify::new(),
                confirm_now: Notify::new(),
            }),
        };
        let me = jobs.clone();
        tokio::spawn(async move {
            match me.load().await {
                Ok((automation, confirmations)) => {
                    let mut s = me.lock();
                    s.automation = automation;
                    s.confirmations = confirmations;
                }
                Err(e) => eprintln!("could not read the QRZ automation settings: {e}"),
            }
            tokio::spawn(worker(me.clone()));
            tokio::spawn(confirmations_schedule(me.clone()));
            while let Some(call) = wanted.recv().await {
                me.want(call);
            }
        });
        jobs
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.inner.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    async fn load(&self) -> Result<(QrzAutomation, ConfirmationsStatus), sqlx::Error> {
        let row = sqlx::query("SELECT * FROM qrz_automation WHERE id = 1")
            .fetch_one(&self.inner.db)
            .await?;
        let flag = |name: &str| row.try_get::<i64, _>(name).map(|v| v != 0);
        Ok((
            QrzAutomation {
                auto_lookup: flag("auto_lookup")?,
                download_confirmations: flag("download_confirmations")?,
            },
            ConfirmationsStatus {
                running: false,
                last_run: row.try_get("confirmations_last_run")?,
                since: row.try_get("confirmations_since")?,
                last_result: row.try_get("confirmations_last_result")?,
                last_failed: flag("confirmations_failed")?,
            },
        ))
    }

    /// Everything the background work is doing.
    pub fn status(&self) -> QrzJobsStatus {
        let s = self.lock();
        QrzJobsStatus {
            automation: s.automation,
            country_fix: s.fix.clone(),
            confirmations: s.confirmations.clone(),
            auto_lookup: AutoLookupStatus {
                queued: s.queue.len() as u64,
                ..s.auto.clone()
            },
        }
    }

    /// Switches automatic lookups and confirmation downloads on or off.
    pub async fn put_automation(&self, a: QrzAutomation) -> Result<QrzAutomation, sqlx::Error> {
        sqlx::query(
            "UPDATE qrz_automation SET auto_lookup = ?, download_confirmations = ? WHERE id = 1",
        )
        .bind(a.auto_lookup)
        .bind(a.download_confirmations)
        .execute(&self.inner.db)
        .await?;
        let switched_on = {
            let mut s = self.lock();
            let was = s.automation.download_confirmations;
            s.automation = a;
            if !a.auto_lookup {
                s.queue.clear();
                s.queued.clear();
            }
            a.download_confirmations && !was
        };
        if switched_on {
            self.inner.confirm_now.notify_one();
        }
        Ok(a)
    }

    /// Asks for a callsign to be looked up when there's time, if automatic lookups are on
    /// and it hasn't been tried lately.
    pub fn want(&self, call: String) {
        let call = call.trim().to_ascii_uppercase();
        if call.is_empty() {
            return;
        }
        let mut s = self.lock();
        if !s.automation.auto_lookup || s.queued.contains(&call) {
            return;
        }
        if s.tried
            .get(&call)
            .is_some_and(|at| at.elapsed() < RETRY_AFTER)
        {
            return;
        }
        if s.queue.len() >= QUEUE_MAX
            && let Some(old) = s.queue.pop_front()
        {
            s.queued.remove(&old);
        }
        s.queued.insert(call.clone());
        s.queue.push_back(call);
        drop(s);
        self.inner.wake.notify_one();
    }

    /// Starts the country fix over every callsign in the log that has a country.
    pub async fn start_country_fix(&self) -> Result<CountryFixStatus, sqlx::Error> {
        if self.lock().fix.running {
            return Ok(self.status().country_fix);
        }
        let calls: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT callsign FROM qsos WHERE country IS NOT NULL AND country <> '' \
             ORDER BY callsign",
        )
        .fetch_all(&self.inner.db)
        .await?;
        let started: String = sqlx::query_scalar("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now')")
            .fetch_one(&self.inner.db)
            .await?;
        {
            let mut s = self.lock();
            s.fix = CountryFixStatus {
                running: !calls.is_empty(),
                total: calls.len() as u64,
                started_at: Some(started.clone()),
                finished_at: calls.is_empty().then_some(started),
                message: calls
                    .is_empty()
                    .then(|| "No QSOs in the log have a country.".to_owned()),
                ..CountryFixStatus::default()
            };
            s.fix_calls = calls.into();
            s.fix_cancel = false;
            s.fix_failures = 0;
        }
        self.inner.wake.notify_one();
        Ok(self.status().country_fix)
    }

    /// Stops the country fix after the callsign being looked up.
    pub fn cancel_country_fix(&self) -> CountryFixStatus {
        let mut s = self.lock();
        if s.fix.running {
            s.fix_cancel = true;
        }
        s.fix.clone()
    }

    /// Starts a confirmations download now, unless one is running.
    pub fn download_confirmations_now(&self) -> ConfirmationsStatus {
        let started = {
            let mut s = self.lock();
            if s.confirmations.running {
                false
            } else {
                s.confirmations.running = true;
                true
            }
        };
        if started {
            let me = self.clone();
            tokio::spawn(async move { me.run_confirmations().await });
        }
        self.status().confirmations
    }

    // -----------------------------------------------------------------------------------------
    // Lookups

    fn next_work(&self) -> Option<Work> {
        let mut s = self.lock();
        if let Some(call) = s.queue.pop_front() {
            s.queued.remove(&call);
            s.tried.insert(call.clone(), Instant::now());
            if s.tried.len() > 20_000 {
                s.tried.retain(|_, at| at.elapsed() < RETRY_AFTER);
            }
            return Some(Work::Auto(call));
        }
        if s.fix.running {
            if s.fix_cancel {
                finish_fix(
                    &mut s,
                    "Stopped. Run it again to carry on: callsigns already looked up go quickly.",
                );
                return None;
            }
            if let Some(call) = s.fix_calls.pop_front() {
                return Some(Work::Fix(call));
            }
            let message = format!(
                "Finished: {} of {} callsigns had QSOs with the QSL address's country; {} QSOs corrected.",
                s.fix.changed_calls, s.fix.total, s.fix.changed_qsos
            );
            finish_fix(&mut s, &message);
        }
        None
    }

    /// Looks a callsign up, saying whether QRZ itself was asked (rather than a saved answer).
    async fn lookup(&self, call: &str) -> (Result<qrz::CallsignInfo, LookupError>, bool) {
        let fresh = matches!(self.inner.qrz.cached(call).await, Ok(Some((_, true))));
        (self.inner.qrz.lookup(call, false).await, !fresh)
    }

    async fn auto_lookup(&self, call: &str) -> bool {
        let (result, asked) = self.lookup(call).await;
        if result.is_ok() {
            let mut s = self.lock();
            s.auto.done += 1;
            s.auto.last = Some(call.to_owned());
        }
        asked
    }

    async fn fix_one(&self, call: &str) -> bool {
        let (result, asked) = self.lookup(call).await;
        let outcome = match result {
            Ok(info) => match self.apply_fix(call, &info).await {
                Ok(change) => Ok(change),
                Err(e) => Err(format!("database error: {e}")),
            },
            Err(LookupError::NotFound) => {
                self.lock().fix.not_found += 1;
                Ok(None)
            }
            Err(LookupError::NotConfigured) => {
                let mut s = self.lock();
                finish_fix(
                    &mut s,
                    "Stopped: QRZ lookups aren't set up. Enter your QRZ username and password, \
                     and tick Look up callsigns, in Settings, QRZ.com.",
                );
                return asked;
            }
            Err(e) => Err(e.to_string()),
        };
        let mut s = self.lock();
        s.fix.done += 1;
        match outcome {
            Ok(change) => {
                s.fix_failures = 0;
                if let Some(change) = change {
                    s.fix.changed_calls += 1;
                    s.fix.changed_qsos += change.qsos;
                    s.fix.changes.insert(0, change);
                    s.fix.changes.truncate(CHANGES_KEPT);
                }
            }
            Err(why) => {
                s.fix.failed += 1;
                s.fix_failures += 1;
                if s.fix_failures >= FAILURES_TO_STOP {
                    let message = format!(
                        "Stopped after {FAILURES_TO_STOP} lookups in a row failed. The last: {why}. \
                         Run it again later to carry on."
                    );
                    finish_fix(&mut s, &message);
                }
            }
        }
        asked
    }

    /// Changes the country of a callsign's QSOs from its QSL address's country to its own,
    /// where they differ and the QSO has the address's.
    async fn apply_fix(
        &self,
        call: &str,
        info: &qrz::CallsignInfo,
    ) -> Result<Option<CountryChange>, sqlx::Error> {
        let (Some(land), Some(mailing)) = (info.country.as_deref(), info.qsl_country.as_deref())
        else {
            return Ok(None);
        };
        let (land, mailing) = (land.trim(), mailing.trim());
        if land.is_empty() || mailing.is_empty() || land.eq_ignore_ascii_case(mailing) {
            return Ok(None);
        }
        let ids: Vec<i64> = sqlx::query_scalar(
            "UPDATE qsos SET country = ?1 WHERE callsign = ?2 AND country = ?3 COLLATE NOCASE \
             RETURNING id",
        )
        .bind(land)
        .bind(call)
        .bind(mailing)
        .fetch_all(&self.inner.db)
        .await?;
        if ids.is_empty() {
            return Ok(None);
        }
        self.inner.events.publish(ServerEvent::LogChanged);
        Ok(Some(CountryChange {
            call: call.to_owned(),
            from: mailing.to_owned(),
            to: land.to_owned(),
            qsos: ids.len() as u64,
        }))
    }

    // -----------------------------------------------------------------------------------------
    // Confirmations

    async fn run_confirmations(&self) {
        let outcome = self.download_confirmations().await;
        let now: String = sqlx::query_scalar("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now')")
            .fetch_one(&self.inner.db)
            .await
            .unwrap_or_default();
        let (text, failed, since) = match outcome {
            Ok((text, since)) => (text, false, Some(since)),
            Err(why) => (why, true, None),
        };
        let since = since.or_else(|| self.lock().confirmations.since.clone());
        if let Err(e) = sqlx::query(
            "UPDATE qrz_automation SET confirmations_last_run = ?, confirmations_last_result = ?, \
             confirmations_failed = ?, confirmations_since = ? WHERE id = 1",
        )
        .bind(&now)
        .bind(&text)
        .bind(failed)
        .bind(&since)
        .execute(&self.inner.db)
        .await
        {
            eprintln!("could not save the QRZ confirmations result: {e}");
        }
        let mut s = self.lock();
        s.confirmations = ConfirmationsStatus {
            running: false,
            last_run: Some(now),
            since,
            last_result: Some(text),
            last_failed: failed,
        };
    }

    /// Downloads confirmed records from the QRZ logbook (changed since the last download, or
    /// all of them the first time) and marks the matching QSOs. Returns what happened, and
    /// the date the next download should start from.
    async fn download_confirmations(&self) -> Result<(String, String), String> {
        let (_, secrets) = self
            .inner
            .qrz
            .credentials()
            .await
            .map_err(|e| format!("database error: {e}"))?;
        let Some(key) = secrets.api_key.filter(|k| !k.trim().is_empty()) else {
            return Err(
                "No QRZ Logbook API key is stored: enter it in Settings, QRZ.com.".to_owned(),
            );
        };
        let since = self.lock().confirmations.since.clone();
        // Today's date less a day, so records changed late in the day aren't missed next time.
        let next_since: String = sqlx::query_scalar("SELECT date('now', '-1 day')")
            .fetch_one(&self.inner.db)
            .await
            .map_err(|e| format!("database error: {e}"))?;
        let mut after = 0u64;
        let mut total = store::ConfirmationsApplied::default();
        for _page in 0..400 {
            let mut option = String::new();
            if let Some(since) = &since {
                option.push_str(&format!("MODSINCE:{since},"));
            }
            option.push_str(&format!("STATUS:CONFIRMED,MAX:{PAGE},AFTERLOGID:{after}"));
            let body = self
                .inner
                .qrz
                .logbook_text(&key, &[("ACTION", "FETCH"), ("OPTION", &option)])
                .await
                .map_err(|e| format!("QRZ couldn't be reached: {e}"))?;
            let reply = qrz::parse_fetch_reply(&body);
            let Some(adif) = reply.adif else {
                if reply.result.eq_ignore_ascii_case("FAIL") && reply.count > 0 {
                    return Err(format!(
                        "QRZ refused the download: {}",
                        reply.reason.unwrap_or_else(|| "no reason given".into())
                    ));
                }
                if reply.result.eq_ignore_ascii_case("FAIL")
                    && reply.reason.as_deref().is_some_and(|r| {
                        let r = r.to_ascii_lowercase();
                        r.contains("invalid") || r.contains("key") || r.contains("auth")
                    })
                {
                    return Err(format!(
                        "QRZ refused the download: {}",
                        reply.reason.unwrap_or_default()
                    ));
                }
                break;
            };
            let page = store::apply_qrz_confirmations(&self.inner.db, &adif, 5)
                .await
                .map_err(|e| format!("couldn't read QRZ's records: {e:?}"))?;
            total.records += page.records;
            total.confirmed += page.confirmed;
            total.already += page.already;
            total.not_in_log += page.not_in_log;
            total.invalid += page.invalid;
            if page.confirmed > 0 {
                self.inner.events.publish(ServerEvent::LogChanged);
            }
            match page.max_logid {
                Some(max) if page.records >= PAGE && max > after => after = max,
                _ => break,
            }
        }
        let mut text = format!(
            "{} confirmed QSOs from QRZ: {} newly marked confirmed, {} already were",
            total.records, total.confirmed, total.already
        );
        if total.not_in_log > 0 {
            text.push_str(&format!(
                ", {} not in this log (not added)",
                total.not_in_log
            ));
        }
        if total.invalid > 0 {
            text.push_str(&format!(", {} unreadable", total.invalid));
        }
        text.push('.');
        Ok((text, next_since))
    }
}

fn finish_fix(s: &mut State, message: &str) {
    s.fix.running = false;
    s.fix.message = Some(message.to_owned());
    s.fix.finished_at = Some(chrono_now());
    s.fix_calls.clear();
    s.fix_cancel = false;
}

/// The time now, ISO 8601 UTC, without a database round trip.
fn chrono_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = secs / 86_400;
    let rem = secs % 86_400;
    let (y, m, d) = civil_from_days(days as i64);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// The calendar date of a day number counted from 1970-01-01 (Howard Hinnant's algorithm).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

async fn worker(jobs: QrzJobs) {
    loop {
        let Some(work) = jobs.next_work() else {
            tokio::select! {
                () = jobs.inner.wake.notified() => {}
                () = tokio::time::sleep(Duration::from_secs(5)) => {}
            }
            continue;
        };
        let asked = match work {
            Work::Auto(call) => jobs.auto_lookup(&call).await,
            Work::Fix(call) => jobs.fix_one(&call).await,
        };
        if asked {
            tokio::time::sleep(PACE).await;
        }
    }
}

async fn confirmations_schedule(jobs: QrzJobs) {
    let mut wait = CONFIRM_FIRST;
    loop {
        tokio::select! {
            () = tokio::time::sleep(wait) => {}
            () = jobs.inner.confirm_now.notified() => {}
        }
        wait = CONFIRM_EVERY;
        if jobs.lock().automation.download_confirmations {
            jobs.download_confirmations_now();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_from_day_numbers() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_792), (2026, 12, 5));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    }
}
