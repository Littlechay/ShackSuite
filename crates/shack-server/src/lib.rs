//! Shack Server library.
//!
//! The router is built in [`api`], separately from `main`, so it can be tested without binding
//! a socket.

pub mod api;
pub mod aurora;
pub mod clublog;
pub mod cluster;
pub mod db;
pub mod drap;
pub mod dxcc;
pub mod dxped;
pub mod eqsl;
pub mod events;
pub mod feed;
pub mod forecast;
pub mod hamlib;
pub mod ionosondes;
pub mod iota;
pub mod lotw;
pub mod prop;
pub mod pskreporter;
pub mod qrz;
pub mod qrz_jobs;
pub mod rig;
pub mod secrets;
pub mod solar;
pub mod spots;
pub mod store;
pub mod wsjtx;

pub use api::{ApiDoc, app};

use clublog::{Clublog, ClublogUrls};
use cluster::ClusterHandle;
use dxcc::Dxcc;
use eqsl::{Eqsl, EqslUrls};
use events::EventBus;
use iota::{Iota, IotaUrls};
use lotw::{Lotw, LotwUrls};
use pskreporter::PskReporter;
use qrz::{Qrz, QrzUrls};
use qrz_jobs::QrzJobs;
use rig::Rig;
use secrets::MachineKey;
use sqlx::SqlitePool;
use wsjtx::WsjtxHandle;

/// State shared by all request handlers.
#[derive(Clone)]
pub struct AppState {
    /// Connection pool for the server's database.
    pub db: SqlitePool,
    /// Where live events are published for connected clients.
    pub events: EventBus,
    /// The connection to the DX cluster node.
    pub cluster: ClusterHandle,
    /// DXCC entity data and the worked-entity index.
    pub dxcc: Dxcc,
    /// The listener for WSJT-X's UDP messages.
    pub wsjtx: WsjtxHandle,
    /// QRZ.com lookups and logbook upload.
    pub qrz: Qrz,
    /// Background QRZ.com work: automatic lookups, the country fix, confirmations.
    pub qrz_jobs: QrzJobs,
    /// ARRL Logbook of the World: confirmation downloads and TQSL uploads.
    pub lotw: Lotw,
    /// eQSL.cc: uploads and inbox downloads.
    pub eqsl: Eqsl,
    /// The IOTA directory and the IOTA finder.
    pub iota: Iota,
    /// Club Log: uploads and log matches.
    pub clublog: Clublog,
    /// The live feed of PSK Reporter reports of this station.
    pub pskreporter: PskReporter,
    /// The radio, through Hamlib's rigctld.
    pub rig: Rig,
    /// Live propagation paths, from spots, decodes and PSK Reporter.
    pub prop: prop::Propagation,
    /// Sun and geomagnetic indices from NOAA.
    pub solar: solar::Solar,
    /// The aurora forecast from NOAA.
    pub aurora: aurora::Aurora,
    /// The D-region absorption map from NOAA.
    pub drap: drap::Drap,
    /// The latest ionosonde readings.
    pub ionosondes: ionosondes::Ionosondes,
    /// Propagation forecasts from the built-in model.
    pub forecast: forecast::Forecast,
    /// DXpeditions on the air now, and where they are being heard.
    pub dxped: dxped::Dxpeditions,
}

impl AppState {
    /// Builds the state with a key that lasts only as long as the process, and the real QRZ
    /// addresses: for tests. Needs a running Tokio runtime.
    pub fn new(db: SqlitePool) -> Self {
        Self::with(db, MachineKey::ephemeral(), QrzUrls::default())
    }

    /// Builds the state and starts the server's background tasks. Needs a running Tokio
    /// runtime.
    pub fn with(db: SqlitePool, key: MachineKey, qrz_urls: QrzUrls) -> Self {
        Self::with_urls(db, key, qrz_urls, LotwUrls::default())
    }

    /// [`AppState::with`], with LoTW's address too (tests point it at a stand-in).
    pub fn with_urls(
        db: SqlitePool,
        key: MachineKey,
        qrz_urls: QrzUrls,
        lotw_urls: LotwUrls,
    ) -> Self {
        Self::with_all_urls(
            db,
            key,
            qrz_urls,
            lotw_urls,
            EqslUrls::default(),
            IotaUrls::default(),
            ClublogUrls::default(),
        )
    }

    /// [`AppState::with_urls`], with eQSL's, the IOTA directory's and Club Log's addresses too.
    pub fn with_all_urls(
        db: SqlitePool,
        key: MachineKey,
        qrz_urls: QrzUrls,
        lotw_urls: LotwUrls,
        eqsl_urls: EqslUrls,
        iota_urls: IotaUrls,
        clublog_urls: ClublogUrls,
    ) -> Self {
        let events = EventBus::new();
        let dxcc = Dxcc::new(db.clone());
        // Listening before anything else starts, so no early event is missed.
        let prop = prop::Propagation::start(db.clone(), events.clone(), dxcc.clone());
        let solar = solar::Solar::new(events.clone());
        let aurora = aurora::Aurora::new(events.clone());
        let drap = drap::Drap::new(events.clone(), drap::source());
        let ionosondes = ionosondes::Ionosondes::new(events.clone(), ionosondes::source());
        let forecast = forecast::Forecast::new(
            db.clone(),
            events.clone(),
            solar.clone(),
            ionosondes.clone(),
        );
        let dxped =
            dxped::Dxpeditions::start(db.clone(), events.clone(), dxcc.clone(), forecast.clone());
        let wsjtx = WsjtxHandle::start(db.clone(), events.clone(), dxcc.clone());
        let cluster = ClusterHandle::start(db.clone(), events.clone(), dxcc.clone());
        let lotw = Lotw::start(db.clone(), key.clone(), lotw_urls, events.clone());
        let eqsl = Eqsl::start(db.clone(), key.clone(), eqsl_urls, events.clone());
        let iota = Iota::new(db.clone(), iota_urls, events.clone());
        let clublog = Clublog::start(db.clone(), key.clone(), clublog_urls, events.clone());
        let qrz = Qrz::start(db.clone(), key, qrz_urls, events.clone());
        let (wanted, wanted_rx) = tokio::sync::mpsc::unbounded_channel();
        dxcc.want_lookups(wanted);
        let qrz_jobs = QrzJobs::start(qrz.clone(), db.clone(), events.clone(), wanted_rx);
        let pskreporter = PskReporter::start(db.clone(), events.clone(), dxcc.clone());
        let rig = Rig::start(db.clone(), events.clone());
        Self {
            db,
            events,
            cluster,
            dxcc,
            wsjtx,
            qrz,
            qrz_jobs,
            lotw,
            eqsl,
            iota,
            clublog,
            pskreporter,
            rig,
            prop,
            solar,
            aurora,
            drap,
            ionosondes,
            forecast,
            dxped,
        }
    }
}
