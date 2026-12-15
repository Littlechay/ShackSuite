//! Live events pushed to clients over the `/api/v1/events` stream.

use std::convert::Infallible;
use std::time::Duration;

use axum::response::sse::{Event, KeepAlive, Sse};
use futures_util::Stream;
use futures_util::stream;
use shackcore::cluster::{ClusterLine, ClusterStatus};
use shackcore::pskreporter::{PskReport, PskReporterStatus};
use shackcore::rig::RigState;
use shackcore::spot::Spot;
use shackcore::wsjtx::{Decode, QsoLoggedEvent, WsjtxLink};
use tokio::sync::broadcast;

/// Something that happened on the server that connected clients should hear about.
#[derive(Debug, Clone)]
pub enum ServerEvent {
    /// The cluster connection changed state.
    ClusterStatus(ClusterStatus),
    /// A new spot arrived.
    Spot(Box<Spot>),
    /// A raw line from the cluster node.
    ClusterLine(ClusterLine),
    /// The link to WSJT-X changed, or WSJT-X reported a new status.
    WsjtxStatus(Box<WsjtxLink>),
    /// WSJT-X decoded a message.
    WsjtxDecode(Box<Decode>),
    /// WSJT-X cleared its decode window.
    WsjtxClear,
    /// A QSO was logged by another program (WSJT-X), so the log has changed.
    QsoLogged(QsoLoggedEvent),
    /// The server changed a QSO by itself (filling in details from QRZ.com), so clients
    /// showing the log should reload it. Carries the QSO's id.
    QsoUpdated(i64),
    /// The link to PSK Reporter's live feed changed.
    PskStatus(Box<PskReporterStatus>),
    /// A station reported hearing this one.
    PskReport(Box<PskReport>),
    /// The radio's frequency, mode, PTT or link changed.
    RigState(Box<RigState>),
    /// New sun and geomagnetic indices from NOAA.
    Solar(Box<shackcore::solar::SolarIndices>),
    /// A new aurora forecast from NOAA.
    Aurora(std::sync::Arc<shackcore::aurora::AuroraMap>),
    /// A new D-region absorption map from NOAA.
    Drap(std::sync::Arc<shackcore::drap::DrapMap>),
    /// New ionosonde readings.
    Ionosondes(std::sync::Arc<shackcore::ionosonde::IonosondeSet>),
    /// The MUF map for now, worked out again.
    Muf(std::sync::Arc<shackcore::ionosphere::predict::MufMap>),
    /// The server changed many QSOs at once (confirmations downloaded, countries fixed), so
    /// clients showing the log should reload it.
    LogChanged,
    /// New DXpedition reports, or a change in who is followed: clients showing the
    /// DXpeditions screen should ask again for their window. Sent at most every five seconds.
    DxpedChanged,
    /// The station's equipment, or what is in use, changed.
    Equipment(Box<shackcore::equipment::Equipment>),
}

impl ServerEvent {
    /// The server-sent-events name and JSON body.
    fn to_sse(&self) -> Event {
        let (name, json) = match self {
            Self::ClusterStatus(s) => ("cluster_status", serde_json::to_string(s)),
            Self::Spot(s) => ("spot", serde_json::to_string(s)),
            Self::ClusterLine(l) => ("cluster_line", serde_json::to_string(l)),
            Self::WsjtxStatus(s) => ("wsjtx_status", serde_json::to_string(s)),
            Self::WsjtxDecode(d) => ("wsjtx_decode", serde_json::to_string(d)),
            Self::Solar(s) => ("solar", serde_json::to_string(s)),
            Self::Aurora(a) => ("aurora", serde_json::to_string(a.as_ref())),
            Self::Drap(d) => ("drap", serde_json::to_string(d.as_ref())),
            Self::Ionosondes(i) => ("ionosondes", serde_json::to_string(i.as_ref())),
            Self::Muf(m) => ("muf", serde_json::to_string(m.as_ref())),
            Self::WsjtxClear => ("wsjtx_clear", Ok("{}".to_owned())),
            Self::QsoLogged(q) => ("qso_logged", serde_json::to_string(q)),
            Self::QsoUpdated(id) => ("qso_updated", Ok(format!("{{\"id\":{id}}}"))),
            Self::PskStatus(s) => ("psk_status", serde_json::to_string(s)),
            Self::PskReport(r) => ("psk_report", serde_json::to_string(r)),
            Self::RigState(r) => ("rig_state", serde_json::to_string(r)),
            Self::LogChanged => ("log_changed", Ok("{}".to_owned())),
            Self::DxpedChanged => ("dxped_changed", Ok("{}".to_owned())),
            Self::Equipment(e) => ("equipment_changed", serde_json::to_string(e)),
        };
        Event::default()
            .event(name)
            .data(json.unwrap_or_else(|_| "{}".into()))
    }
}

/// Where events are published. Cheap to clone; every clone feeds the same subscribers.
#[derive(Clone)]
pub struct EventBus {
    sender: broadcast::Sender<ServerEvent>,
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}

impl EventBus {
    pub fn new() -> Self {
        Self {
            sender: broadcast::channel(2048).0,
        }
    }

    /// Publishes an event. Nobody listening is not an error.
    pub fn publish(&self, event: ServerEvent) {
        let _ = self.sender.send(event);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<ServerEvent> {
        self.sender.subscribe()
    }
}

/// An event stream for one client: `first` immediately, then everything published after,
/// with periodic keep-alives so idle connections are not dropped by proxies.
pub fn sse_stream(
    first: ServerEvent,
    receiver: broadcast::Receiver<ServerEvent>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let stream = stream::unfold((receiver, Some(first)), |(mut rx, first)| async move {
        if let Some(event) = first {
            return Some((Ok(event.to_sse()), (rx, None)));
        }
        loop {
            match rx.recv().await {
                Ok(event) => return Some((Ok(event.to_sse()), (rx, None))),
                // A slow client missed some events. It carries on from the next one.
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => return None,
            }
        }
    });
    Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
}
