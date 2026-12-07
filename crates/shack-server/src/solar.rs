//! Sun and geomagnetic indices from NOAA SWPC (`shackcore::solar` reads the files), fetched
//! every 15 minutes once a client first asks for them, and pushed as the `solar` event when
//! they change. `SHACK_SWPC_URL` points the server at a stand-in for testing.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use shackcore::solar::{SolarIndices, parse_flux, parse_kp, parse_ssn, parse_xray};
use tokio::time::sleep;

use crate::events::{EventBus, ServerEvent};

const DEFAULT_URL: &str = "https://services.swpc.noaa.gov";
const EVERY: Duration = Duration::from_secs(15 * 60);
/// After a failed fetch, try again sooner.
const RETRY: Duration = Duration::from_secs(2 * 60);

#[derive(Clone)]
pub struct Solar {
    inner: Arc<Inner>,
}

struct Inner {
    bus: EventBus,
    base: String,
    latest: Mutex<SolarIndices>,
    started: AtomicBool,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Solar {
    pub fn new(bus: EventBus) -> Self {
        let base = std::env::var("SHACK_SWPC_URL").unwrap_or_else(|_| DEFAULT_URL.into());
        Self {
            inner: Arc::new(Inner {
                bus,
                base: base.trim_end_matches('/').to_owned(),
                latest: Mutex::new(SolarIndices::default()),
                started: AtomicBool::new(false),
            }),
        }
    }

    /// The latest indices. The first call starts the fetching, so a server nobody looks at
    /// makes no requests.
    pub fn latest(&self) -> SolarIndices {
        if !self.inner.started.swap(true, Ordering::SeqCst) {
            tokio::spawn(run(self.inner.clone()));
        }
        lock(&self.inner.latest).clone()
    }

    /// Fetches now, for tests and for the first request.
    pub async fn refresh(&self) -> SolarIndices {
        fetch_all(&self.inner).await
    }
}

async fn run(inner: Arc<Inner>) {
    loop {
        let got = fetch_all(&inner).await;
        sleep(if got.error.is_some() { RETRY } else { EVERY }).await;
    }
}

async fn fetch_all(inner: &Inner) -> SolarIndices {
    let http = match reqwest::Client::builder()
        .user_agent(concat!("ShackSuite/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(20))
        .build()
    {
        Ok(c) => c,
        Err(e) => return failed(inner, e.to_string()),
    };
    let get = |path: &'static str| {
        let http = http.clone();
        let url = format!("{}{path}", inner.base);
        async move {
            http.get(&url)
                .send()
                .await
                .and_then(reqwest::Response::error_for_status)
                .map_err(|e| format!("{path}: {e}"))?
                .text()
                .await
                .map_err(|e| format!("{path}: {e}"))
        }
    };
    let (flux, ssn, kp, xray, cycle) = tokio::join!(
        get("/json/f107_cm_flux.json"),
        get("/json/solar-cycle/swpc_observed_ssn.json"),
        get("/products/noaa-planetary-k-index.json"),
        get("/json/goes/primary/xrays-6-hour.json"),
        get("/json/solar-cycle/predicted-solar-cycle.json"),
    );
    let mut next = lock(&inner.latest).clone();
    let mut errors = Vec::new();
    match flux.and_then(|t| parse_flux(&t)) {
        Ok((v, t)) => (next.sfi, next.sfi_time) = (Some(v), Some(t)),
        Err(e) => errors.push(e),
    }
    match ssn.and_then(|t| parse_ssn(&t)) {
        Ok((v, d)) => (next.ssn, next.ssn_date) = (Some(v), Some(d)),
        Err(e) => errors.push(e),
    }
    match kp.and_then(|t| parse_kp(&t)) {
        Ok((k, t, a)) => (next.k, next.k_time, next.a) = (Some(k), Some(t), a.or(next.a)),
        Err(e) => errors.push(e),
    }
    match xray.and_then(|t| parse_xray(&t)) {
        Ok((c, t)) => (next.xray, next.xray_time) = (Some(c), Some(t)),
        Err(e) => errors.push(e),
    }
    match cycle.and_then(|t| shackcore::solar::parse_predicted_cycle(&t)) {
        Ok(months) => next.smoothed_ssn = months,
        Err(e) => errors.push(e),
    }
    next.fetched_at = Some(shackcore::pskreporter::iso_utc(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64),
    ));
    next.error = (!errors.is_empty()).then(|| errors.join("; "));
    publish(inner, next)
}

fn failed(inner: &Inner, error: String) -> SolarIndices {
    let mut next = lock(&inner.latest).clone();
    next.error = Some(error);
    publish(inner, next)
}

fn publish(inner: &Inner, next: SolarIndices) -> SolarIndices {
    let changed = {
        let mut latest = lock(&inner.latest);
        let changed = *latest != next;
        *latest = next.clone();
        changed
    };
    if changed {
        inner
            .bus
            .publish(ServerEvent::Solar(Box::new(next.clone())));
    }
    next
}
