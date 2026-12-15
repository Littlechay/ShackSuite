//! Propagation forecasts from the built-in model (`shackcore::ionosphere`): the world MUF
//! map, a path's prospects through the day, and a band's coverage from the station. The
//! model takes the smoothed sunspot number NOAA predicts for the month (from the sun
//! indices) and is corrected by the latest ionosonde readings. The stations' power and
//! antennas come from the equipment in use (see `shackcore::equipment`): on each band, the
//! antenna last used there.
//!
//! A path's forecast also lists its greyline windows: the short spells between the whole
//! hours of the day chart when sunrise or sunset at one end lifts the low bands, each with the
//! chance of a usable signal at its peak.
//!
//! Maps are worked out in ten-minute steps and kept for that long, so many clients asking
//! cost one calculation. The MUF map for now is worked out again every ten minutes once a
//! client has asked for it, and pushed as the `muf` event.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use shackcore::ionosphere::greyline::{self, GreylineWindow};
use shackcore::ionosphere::predict::{self, CoverageMap, LatLon, Mode, MufMap, PathForecast};
use shackcore::ionosphere::{Model, bearing, distance_km, model::civil};
use sqlx::SqlitePool;

use crate::events::{EventBus, ServerEvent};
use crate::ionosondes::Ionosondes;
use crate::solar::Solar;

/// The step maps are worked out in (seconds).
const STEP: i64 = 600;

/// Greyline windows with less chance than this (%) at their peak aren't listed: the lift
/// doesn't open the path.
const MIN_WINDOW_RELIABILITY: f64 = 10.0;

#[derive(Clone)]
pub struct Forecast {
    inner: Arc<Inner>,
}

struct Inner {
    db: SqlitePool,
    bus: EventBus,
    solar: Solar,
    ionosondes: Ionosondes,
    muf: Mutex<HashMap<(i64, u32), Arc<MufMap>>>,
    coverage: Mutex<HashMap<String, Arc<CoverageMap>>>,
    started: AtomicBool,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Why a forecast can't be given.
#[derive(Debug)]
pub enum ForecastError {
    /// The station's grid square isn't set, and no starting place was given.
    NoStation,
    Database(sqlx::Error),
}

impl From<sqlx::Error> for ForecastError {
    fn from(e: sqlx::Error) -> Self {
        Self::Database(e)
    }
}

impl Forecast {
    pub fn new(db: SqlitePool, bus: EventBus, solar: Solar, ionosondes: Ionosondes) -> Self {
        Self {
            inner: Arc::new(Inner {
                db,
                bus,
                solar,
                ionosondes,
                muf: Mutex::new(HashMap::new()),
                coverage: Mutex::new(HashMap::new()),
                started: AtomicBool::new(false),
            }),
        }
    }

    /// Waits (a little) for the sun indices and ionosonde readings the first time, so the
    /// first forecast after the server starts isn't worked out, and kept, without them.
    async fn ready(&self) {
        let wait = Duration::from_secs(10);
        if self.inner.solar.latest().fetched_at.is_none() {
            let _ = tokio::time::timeout(wait, self.inner.solar.refresh()).await;
        }
        let iono = self.inner.ionosondes.latest();
        if iono.fetched_at.is_none() && iono.error.is_none() {
            let _ = tokio::time::timeout(wait, self.inner.ionosondes.refresh()).await;
        }
    }

    /// The model at a moment: the month's sunspot number, and the ionosonde readings.
    fn model(&self, unix: i64) -> Model {
        let (year, month, ..) = civil(unix);
        let r12 = self
            .inner
            .solar
            .latest()
            .r12_for(&format!("{year:04}-{month:02}"));
        let readings = self.inner.ionosondes.latest().measurements(now_unix());
        Model::new(unix, r12).corrected(&readings)
    }

    /// The station's position, from its grid square.
    pub async fn station(&self) -> Result<LatLon, ForecastError> {
        let station = crate::store::get_station(&self.inner.db).await?;
        station
            .and_then(|s| s.grid_square)
            .and_then(|g| shackcore::geo::locator_centre(&g))
            .map(|(lat, lon)| LatLon { lat, lon })
            .ok_or(ForecastError::NoStation)
    }

    /// The MUF map `hours` (0 to 24) ahead of now. The first call starts the map for now
    /// being worked out every ten minutes.
    pub async fn muf(&self, hours: u32) -> Arc<MufMap> {
        if !self.inner.started.swap(true, Ordering::SeqCst) {
            tokio::spawn(run(self.clone()));
        }
        self.muf_at(now_unix(), hours.min(24)).await
    }

    async fn muf_at(&self, now: i64, hours: u32) -> Arc<MufMap> {
        let slot = now - now.rem_euclid(STEP);
        if let Some(m) = lock(&self.inner.muf).get(&(slot, hours)) {
            return m.clone();
        }
        self.ready().await;
        let model = self.model(slot + i64::from(hours) * 3600);
        let map = tokio::task::spawn_blocking(move || MufMap {
            time: shackcore::pskreporter::iso_utc(model.unix()),
            r12: model.r12(),
            corrected_by: model.corrections(),
            grid: predict::muf_map(&model),
        })
        .await
        .map(Arc::new)
        .expect("the MUF map calculation does not panic");
        let mut cache = lock(&self.inner.muf);
        cache.retain(|(s, _), _| *s >= slot);
        cache.insert((slot, hours), map.clone());
        map
    }

    /// A path's prospects through a UTC day (the day containing `day`, Unix seconds; today
    /// when `None`), and now, with the greyline windows in the 24 hours from now (or through
    /// that day).
    pub async fn path(
        &self,
        from: Option<LatLon>,
        to: LatLon,
        mode: Mode,
        day: Option<i64>,
    ) -> Result<PathForecast, ForecastError> {
        let from = match from {
            Some(f) => f,
            None => self.station().await?,
        };
        let equipment = crate::store::get_equipment(&self.inner.db).await?;
        self.ready().await;
        let now = now_unix();
        let asked = day;
        let day = day.unwrap_or(now);
        let midnight = day - day.rem_euclid(86_400);
        let models: Vec<Model> = (0..24)
            .map(|h| self.model(midnight + h * 3600))
            .chain(std::iter::once(self.model(now)))
            .collect();
        let (a, b) = ((from.lat, from.lon), (to.lat, to.lon));

        // The greyline windows, then the model at each one's peak for its chance.
        let (t0, t1) = match asked {
            Some(_) => (midnight, midnight + 86_400),
            None => (now, now + 86_400),
        };
        let spans = tokio::task::spawn_blocking(move || {
            predict::BANDS
                .iter()
                .flat_map(|&(band, mhz)| {
                    greyline::windows(a, b, mhz, t0, t1)
                        .into_iter()
                        .map(move |s| (band, mhz, s))
                })
                .collect::<Vec<_>>()
        })
        .await
        .expect("the greyline calculation does not panic");
        let peaks: Vec<Model> = spans.iter().map(|(_, _, s)| self.model(s.peak)).collect();

        Ok(tokio::task::spawn_blocking(move || {
            let iso = shackcore::pskreporter::iso_utc;
            let mut windows: Vec<GreylineWindow> = spans
                .iter()
                .zip(&peaks)
                .filter_map(|(&(band, mhz, s), model)| {
                    let (chance, without) = predict::reliability_with_greyline_for(
                        model,
                        a,
                        b,
                        mhz,
                        mode,
                        &equipment.link_for(band),
                    );
                    (chance >= MIN_WINDOW_RELIABILITY).then(|| GreylineWindow {
                        band: band.to_owned(),
                        start: iso(s.start),
                        peak: iso(s.peak),
                        end: iso(s.end),
                        gain_db: (s.gain_db * 10.0).round() / 10.0,
                        at: s.at,
                        event: s.event,
                        both_ends: s.both_ends,
                        reliability: chance.round() as u8,
                        reliability_without: without.round() as u8,
                    })
                })
                .collect();
            // ISO times in one format sort as text.
            windows.sort_by(|x, y| x.start.cmp(&y.start).then(x.band.cmp(&y.band)));
            let mut hours: Vec<_> = models
                .iter()
                .map(|m| predict::outlook_for(m, a, b, mode, |band| equipment.link_for(band)))
                .collect();
            let now = hours.pop().expect("the model for now is last");
            PathForecast {
                from,
                to,
                distance_km: distance_km(a, b).round(),
                bearing: bearing(a, b).round(),
                mode,
                r12: models[0].r12(),
                now,
                hours,
                greyline: windows,
            }
        })
        .await
        .expect("the path calculation does not panic"))
    }

    /// The chance of a usable signal on a band from `from` (the station when `None`) to
    /// everywhere, `hours` ahead of now.
    pub async fn coverage(
        &self,
        from: Option<LatLon>,
        band: &str,
        mhz: f64,
        mode: Mode,
        hours: u32,
    ) -> Result<Arc<CoverageMap>, ForecastError> {
        let from = match from {
            Some(f) => f,
            None => self.station().await?,
        };
        let link = crate::store::get_equipment(&self.inner.db)
            .await?
            .link_for(band);
        let now = now_unix();
        let slot = now - now.rem_euclid(STEP);
        let hours = hours.min(24);
        // The stations are part of the key: changing antenna or power is a new map.
        let stations = {
            use std::hash::{Hash, Hasher};
            let mut h = std::hash::DefaultHasher::new();
            format!("{link:?}").hash(&mut h);
            h.finish()
        };
        let key = format!(
            "{slot}/{hours}/{band}/{mode:?}/{:.2}/{:.2}/{stations:x}",
            from.lat, from.lon
        );
        if let Some(c) = lock(&self.inner.coverage).get(&key) {
            return Ok(c.clone());
        }
        self.ready().await;
        let model = self.model(slot + i64::from(hours) * 3600);
        let band = band.to_owned();
        let map = tokio::task::spawn_blocking(move || CoverageMap {
            time: shackcore::pskreporter::iso_utc(model.unix()),
            grid: predict::coverage_for(&model, (from.lat, from.lon), mhz, mode, &link),
            band,
            mode,
            from,
            r12: model.r12(),
            corrected_by: model.corrections(),
        })
        .await
        .map(Arc::new)
        .expect("the coverage calculation does not panic");
        let mut cache = lock(&self.inner.coverage);
        let prefix = format!("{slot}/");
        cache.retain(|k, _| k.starts_with(&prefix));
        cache.insert(key, map.clone());
        Ok(map)
    }
}

/// Works out the map for now every ten minutes and pushes it.
async fn run(forecast: Forecast) {
    loop {
        let map = forecast.muf_at(now_unix(), 0).await;
        forecast.inner.bus.publish(ServerEvent::Muf(map));
        let now = now_unix();
        let wait = STEP - now.rem_euclid(STEP) + 5;
        tokio::time::sleep(Duration::from_secs(wait as u64)).await;
    }
}
