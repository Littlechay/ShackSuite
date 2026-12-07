//! A file fetched over HTTP on a schedule, read by a `shackcore` parser and pushed to
//! clients when it changes. Fetching starts the first time a client asks for it, so a server
//! nobody shows the data for makes no requests.
//!
//! The NOAA absorption map and the ionosonde readings use this; the sun indices and aurora
//! forecast came first and have their own loops.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use tokio::time::sleep;

use crate::events::{EventBus, ServerEvent};

/// What a feed's data has to offer the poller.
pub trait FeedData: Clone + Default + PartialEq + Send + Sync + 'static {
    /// Reads the fetched file.
    fn parse(text: &str) -> Result<Self, String>;
    /// Records when it was last fetched.
    fn set_fetched_at(&mut self, at: Option<String>);
    /// Records why the last fetch failed, or that it didn't.
    fn set_error(&mut self, error: Option<String>);
    /// The event that carries it to clients.
    fn event(data: Arc<Self>) -> ServerEvent;
}

/// Where a feed comes from and how often.
pub struct Source {
    /// The environment variable that points the server at a stand-in, for testing.
    pub env: &'static str,
    pub base: &'static str,
    pub path: &'static str,
    pub every: Duration,
    /// After a failed fetch, try again sooner.
    pub retry: Duration,
}

pub struct Feed<T: FeedData> {
    inner: Arc<Inner<T>>,
}

impl<T: FeedData> Clone for Feed<T> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

struct Inner<T> {
    bus: EventBus,
    url: String,
    path: &'static str,
    every: Duration,
    retry: Duration,
    latest: Mutex<Arc<T>>,
    started: AtomicBool,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl<T: FeedData> Feed<T> {
    pub fn new(bus: EventBus, source: Source) -> Self {
        let base = std::env::var(source.env).unwrap_or_else(|_| source.base.into());
        Self {
            inner: Arc::new(Inner {
                bus,
                url: format!("{}{}", base.trim_end_matches('/'), source.path),
                path: source.path,
                every: source.every,
                retry: source.retry,
                latest: Mutex::new(Arc::new(T::default())),
                started: AtomicBool::new(false),
            }),
        }
    }

    /// The latest data. The first call starts the fetching.
    pub fn latest(&self) -> Arc<T> {
        if !self.inner.started.swap(true, Ordering::SeqCst) {
            tokio::spawn(run(self.inner.clone()));
        }
        lock(&self.inner.latest).clone()
    }

    /// Fetches now, for tests.
    pub async fn refresh(&self) -> Arc<T> {
        fetch(&self.inner).await.0
    }
}

async fn run<T: FeedData>(inner: Arc<Inner<T>>) {
    loop {
        let (_, ok) = fetch(&inner).await;
        sleep(if ok { inner.every } else { inner.retry }).await;
    }
}

async fn fetch<T: FeedData>(inner: &Inner<T>) -> (Arc<T>, bool) {
    let path = inner.path;
    let text = async {
        reqwest::Client::builder()
            .user_agent(concat!("ShackSuite/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| e.to_string())?
            .get(&inner.url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|e| format!("{path}: {e}"))?
            .text()
            .await
            .map_err(|e| format!("{path}: {e}"))
    }
    .await;
    let now = shackcore::pskreporter::iso_utc(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64),
    );
    let (next, ok) = match text.and_then(|t| T::parse(&t)) {
        Ok(mut data) => {
            data.set_fetched_at(Some(now));
            data.set_error(None);
            (data, true)
        }
        // Keep the last data and when it was fetched, and say why it wasn't renewed.
        Err(e) => {
            let mut data = (*lock(&inner.latest).clone()).clone();
            data.set_error(Some(e));
            (data, false)
        }
    };
    (publish(inner, next), ok)
}

fn publish<T: FeedData>(inner: &Inner<T>, next: T) -> Arc<T> {
    let next = Arc::new(next);
    let changed = {
        let mut latest = lock(&inner.latest);
        // The fetch time alone changing isn't news.
        let without_time = |d: &T| {
            let mut d = d.clone();
            d.set_fetched_at(None);
            d
        };
        let same = without_time(&latest) == without_time(&next);
        *latest = next.clone();
        !same
    };
    if changed {
        inner.bus.publish(T::event(next.clone()));
    }
    next
}
