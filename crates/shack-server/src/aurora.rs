//! The aurora forecast from NOAA SWPC's OVATION model (`shackcore::aurora` reads the file),
//! fetched every ten minutes once a client first asks for it, and pushed as the `aurora`
//! event when it changes. `SHACK_SWPC_URL` points the server at a stand-in for testing, as
//! for the sun indices.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use shackcore::aurora::{AuroraMap, parse_ovation};
use tokio::time::sleep;

use crate::events::{EventBus, ServerEvent};

const DEFAULT_URL: &str = "https://services.swpc.noaa.gov";
const PATH: &str = "/json/ovation_aurora_latest.json";
/// SWPC runs the model about every five minutes; every ten is plenty for a map.
const EVERY: Duration = Duration::from_secs(10 * 60);
/// After a failed fetch, try again sooner.
const RETRY: Duration = Duration::from_secs(2 * 60);

#[derive(Clone)]
pub struct Aurora {
    inner: Arc<Inner>,
}

struct Inner {
    bus: EventBus,
    base: String,
    latest: Mutex<Arc<AuroraMap>>,
    started: AtomicBool,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Aurora {
    pub fn new(bus: EventBus) -> Self {
        let base = std::env::var("SHACK_SWPC_URL").unwrap_or_else(|_| DEFAULT_URL.into());
        Self {
            inner: Arc::new(Inner {
                bus,
                base: base.trim_end_matches('/').to_owned(),
                latest: Mutex::new(Arc::new(AuroraMap::default())),
                started: AtomicBool::new(false),
            }),
        }
    }

    /// The latest forecast. The first call starts the fetching, so a server nobody shows the
    /// aurora for makes no requests.
    pub fn latest(&self) -> Arc<AuroraMap> {
        if !self.inner.started.swap(true, Ordering::SeqCst) {
            tokio::spawn(run(self.inner.clone()));
        }
        lock(&self.inner.latest).clone()
    }

    /// Fetches now, for tests.
    pub async fn refresh(&self) -> Arc<AuroraMap> {
        fetch(&self.inner).await
    }
}

async fn run(inner: Arc<Inner>) {
    loop {
        let got = fetch(&inner).await;
        sleep(if got.error.is_some() { RETRY } else { EVERY }).await;
    }
}

async fn fetch(inner: &Inner) -> Arc<AuroraMap> {
    let url = format!("{}{PATH}", inner.base);
    let text = async {
        reqwest::Client::builder()
            .user_agent(concat!("ShackSuite/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| e.to_string())?
            .get(&url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|e| format!("{PATH}: {e}"))?
            .text()
            .await
            .map_err(|e| format!("{PATH}: {e}"))
    }
    .await;
    let next = match text.and_then(|t| parse_ovation(&t)) {
        Ok(mut map) => {
            map.fetched_at = Some(now_iso());
            map
        }
        // Keep the last forecast, and say why it wasn't renewed.
        Err(e) => {
            let mut map = (*lock(&inner.latest).clone()).clone();
            map.error = Some(e);
            map
        }
    };
    publish(inner, next)
}

fn now_iso() -> String {
    shackcore::pskreporter::iso_utc(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64),
    )
}

fn publish(inner: &Inner, next: AuroraMap) -> Arc<AuroraMap> {
    let next = Arc::new(next);
    let changed = {
        let mut latest = lock(&inner.latest);
        // The fetch time alone changing isn't news.
        let same = latest.cells == next.cells
            && latest.forecast == next.forecast
            && latest.error == next.error;
        *latest = next.clone();
        !same
    };
    if changed {
        inner.bus.publish(ServerEvent::Aurora(next.clone()));
    }
    next
}
