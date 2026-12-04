//! Shack Server library.
//!
//! The router is built in [`api`], separately from `main`, so it can be tested without binding
//! a socket.

pub mod api;
pub mod cluster;
pub mod db;
pub mod dxcc;
pub mod events;
pub mod pskreporter;
pub mod qrz;
pub mod rig;
pub mod secrets;
pub mod spots;
pub mod store;
pub mod wsjtx;

pub use api::{ApiDoc, app};

use cluster::ClusterHandle;
use dxcc::Dxcc;
use events::EventBus;
use pskreporter::PskReporter;
use qrz::{Qrz, QrzUrls};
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
    /// The live feed of PSK Reporter reports of this station.
    pub pskreporter: PskReporter,
    /// The radio, through Hamlib's rigctld.
    pub rig: Rig,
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
        let events = EventBus::new();
        let dxcc = Dxcc::new(db.clone());
        let wsjtx = WsjtxHandle::start(db.clone(), events.clone(), dxcc.clone());
        let cluster = ClusterHandle::start(db.clone(), events.clone(), dxcc.clone());
        let qrz = Qrz::start(db.clone(), key, qrz_urls, events.clone());
        let pskreporter = PskReporter::start(db.clone(), events.clone(), dxcc.clone());
        let rig = Rig::start(db.clone(), events.clone());
        Self {
            db,
            events,
            cluster,
            dxcc,
            wsjtx,
            qrz,
            pskreporter,
            rig,
        }
    }
}
