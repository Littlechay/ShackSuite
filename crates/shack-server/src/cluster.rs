//! The server's connection to a DX cluster node.
//!
//! One background task owns the telnet connection. It logs in, sends the user's login
//! commands, turns `DX de ...` lines into stored spots and events, carries commands typed by
//! clients, and reconnects with a growing delay if the node drops the connection. Clients
//! never talk to the node themselves, so any number of them can watch the same feed.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use shackcore::cluster::{ClusterLine, ClusterState, ClusterStatus};
use shackcore::spot::{parse_show_dx_line, parse_spot_line};
use shackcore::telnet::{TelnetFilter, looks_like_login_prompt};
use sqlx::SqlitePool;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio::time::{Instant, sleep_until, timeout};

use crate::dxcc::Dxcc;
use crate::events::{EventBus, ServerEvent};
use crate::spots;

/// Delays used by the connection manager. Tests shorten them.
#[derive(Debug, Clone, Copy)]
pub struct Timing {
    pub connect_timeout: Duration,
    /// How long to wait for a login prompt before sending the callsign regardless.
    pub login_fallback: Duration,
    /// Pause after logging in before the login commands are sent.
    pub command_start_delay: Duration,
    /// Pause between login commands.
    pub command_gap: Duration,
    /// A quiet connection gets a blank line this often, so a dead one is noticed.
    pub keepalive: Duration,
    /// Delay before the first reconnection attempt; it doubles up to `max_retry`.
    pub first_retry: Duration,
    pub max_retry: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(10),
            login_fallback: Duration::from_secs(5),
            command_start_delay: Duration::from_millis(1500),
            command_gap: Duration::from_millis(500),
            keepalive: Duration::from_secs(300),
            first_retry: Duration::from_secs(5),
            max_retry: Duration::from_secs(60),
        }
    }
}

const MAX_LINE_BYTES: usize = 4096;
/// Spots are purged after this many insertions.
const PURGE_EVERY: u32 = 200;

/// Everything needed to connect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub host: String,
    pub port: u16,
    pub callsign: String,
    pub login_commands: Vec<String>,
    pub retention_hours: u32,
}

/// Why a connection could not be requested.
#[derive(Debug, PartialEq, Eq)]
pub enum TargetError {
    NoHost,
    NoCallsign,
    Db(String),
}

impl TargetError {
    pub fn message(&self) -> String {
        match self {
            Self::NoHost => "Choose a cluster node in the cluster settings first.".into(),
            Self::NoCallsign => "Set your callsign in the station settings first.".into(),
            Self::Db(m) => m.clone(),
        }
    }
}

/// Builds a [`Target`] from the stored cluster settings and the station callsign.
pub async fn resolve_target(db: &SqlitePool) -> Result<Target, TargetError> {
    let db_err = |e: sqlx::Error| TargetError::Db(e.to_string());
    let settings = spots::get_cluster_settings(db).await.map_err(db_err)?;
    if settings.host.is_empty() {
        return Err(TargetError::NoHost);
    }
    let callsign = match settings.login_callsign.clone() {
        Some(c) => c,
        None => crate::store::get_station(db)
            .await
            .map_err(db_err)?
            .map(|s| s.callsign)
            .filter(|c| !c.is_empty())
            .ok_or(TargetError::NoCallsign)?,
    };
    Ok(Target {
        host: settings.host,
        port: settings.port,
        callsign,
        login_commands: settings.login_commands,
        retention_hours: settings.retention_hours,
    })
}

enum Command {
    Connect(Target),
    Disconnect,
    Send(String),
}

/// Why sending a command failed.
#[derive(Debug, PartialEq, Eq)]
pub enum SendError {
    NotConnected,
}

struct Inner {
    status: Mutex<ClusterStatus>,
    bus: EventBus,
    commands: mpsc::Sender<Command>,
    timing: Timing,
    dxcc: Dxcc,
}

impl Inner {
    fn set_status(&self, status: ClusterStatus) {
        *self.status.lock().unwrap_or_else(|e| e.into_inner()) = status.clone();
        self.bus.publish(ServerEvent::ClusterStatus(status));
    }

    fn status(&self) -> ClusterStatus {
        self.status
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

fn status_for(state: ClusterState, target: &Target, message: Option<String>) -> ClusterStatus {
    ClusterStatus {
        state,
        host: Some(target.host.clone()),
        port: Some(target.port),
        callsign: Some(target.callsign.clone()),
        message,
    }
}

/// Handle to the cluster connection. Cheap to clone.
#[derive(Clone)]
pub struct ClusterHandle {
    inner: Arc<Inner>,
}

impl ClusterHandle {
    /// Starts the connection manager. If the settings ask for it, it connects at once.
    pub fn start(db: SqlitePool, bus: EventBus, dxcc: Dxcc) -> Self {
        Self::start_with(db, bus, dxcc, Timing::default())
    }

    /// As [`start`](Self::start), with custom delays.
    pub fn start_with(db: SqlitePool, bus: EventBus, dxcc: Dxcc, timing: Timing) -> Self {
        let (tx, rx) = mpsc::channel(64);
        let inner = Arc::new(Inner {
            status: Mutex::new(ClusterStatus::default()),
            bus,
            commands: tx,
            timing,
            dxcc,
        });
        tokio::spawn(supervise(inner.clone(), db, rx));
        Self { inner }
    }

    pub fn status(&self) -> ClusterStatus {
        self.inner.status()
    }

    /// Connects (or switches) to the node. Returns immediately; progress is reported through
    /// the status and the event stream.
    pub async fn connect(&self, target: Target) {
        self.inner
            .set_status(status_for(ClusterState::Connecting, &target, None));
        let _ = self.inner.commands.send(Command::Connect(target)).await;
    }

    /// Disconnects and stops any reconnection attempts.
    pub async fn disconnect(&self) {
        let _ = self.inner.commands.send(Command::Disconnect).await;
    }

    /// Sends a command line to the node.
    pub async fn send(&self, line: String) -> Result<(), SendError> {
        if self.status().state != ClusterState::Connected {
            return Err(SendError::NotConnected);
        }
        self.inner
            .commands
            .send(Command::Send(line))
            .await
            .map_err(|_| SendError::NotConnected)
    }
}

/// How a session ended.
enum End {
    /// The user disconnected (or the handle went away).
    Stopped,
    /// The user asked for a different node.
    Switch(Target),
    /// The connection failed or dropped.
    Lost {
        message: String,
        was_logged_in: bool,
    },
}

async fn supervise(inner: Arc<Inner>, db: SqlitePool, mut rx: mpsc::Receiver<Command>) {
    let mut want: Option<Target> = None;
    if let Ok(settings) = spots::get_cluster_settings(&db).await
        && settings.auto_connect
        && let Ok(target) = resolve_target(&db).await
    {
        inner.set_status(status_for(ClusterState::Connecting, &target, None));
        want = Some(target);
    }
    let mut retry = inner.timing.first_retry;

    loop {
        let Some(target) = want.clone() else {
            match rx.recv().await {
                None => return,
                Some(Command::Connect(t)) => {
                    want = Some(t);
                    retry = inner.timing.first_retry;
                }
                Some(_) => {}
            }
            continue;
        };

        match run_session(&inner, &db, &target, &mut rx).await {
            End::Stopped => {
                want = None;
                inner.set_status(ClusterStatus::default());
            }
            End::Switch(t) => {
                inner.set_status(status_for(ClusterState::Connecting, &t, None));
                want = Some(t);
                retry = inner.timing.first_retry;
            }
            End::Lost {
                message,
                was_logged_in,
            } => {
                if was_logged_in {
                    retry = inner.timing.first_retry;
                }
                inner.set_status(status_for(
                    ClusterState::Reconnecting,
                    &target,
                    Some(format!("{message}. Trying again in {} s.", retry.as_secs())),
                ));
                let wake = Instant::now() + retry;
                retry = (retry * 2).min(inner.timing.max_retry);
                loop {
                    tokio::select! {
                        () = sleep_until(wake) => break,
                        command = rx.recv() => match command {
                            None => return,
                            Some(Command::Disconnect) => {
                                want = None;
                                inner.set_status(ClusterStatus::default());
                                break;
                            }
                            Some(Command::Connect(t)) => {
                                inner.set_status(status_for(ClusterState::Connecting, &t, None));
                                want = Some(t);
                                retry = inner.timing.first_retry;
                                break;
                            }
                            Some(Command::Send(_)) => {}
                        },
                    }
                }
            }
        }
    }
}

fn friendly(e: &std::io::Error) -> String {
    use std::io::ErrorKind::*;
    match e.kind() {
        ConnectionRefused => "The node refused the connection (check the host and port)".into(),
        TimedOut => "The connection timed out".into(),
        NotFound => "Could not find that host".into(),
        _ => format!("Connection problem: {e}"),
    }
}

async fn run_session(
    inner: &Arc<Inner>,
    db: &SqlitePool,
    target: &Target,
    rx: &mut mpsc::Receiver<Command>,
) -> End {
    let address = format!("{}:{}", target.host, target.port);
    let stream = match timeout(inner.timing.connect_timeout, TcpStream::connect(&address)).await {
        Err(_) => {
            return End::Lost {
                message: "The connection timed out".into(),
                was_logged_in: false,
            };
        }
        Ok(Err(e)) => {
            return End::Lost {
                message: friendly(&e),
                was_logged_in: false,
            };
        }
        Ok(Ok(s)) => s,
    };
    let _ = stream.set_nodelay(true);
    let (mut reader, mut writer) = stream.into_split();

    let mut filter = TelnetFilter::new();
    let mut pending: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 4096];
    let mut logged_in = false;
    let login_at = Instant::now() + inner.timing.login_fallback;
    let mut queued: VecDeque<String> = target.login_commands.iter().cloned().collect();
    let mut next_command_at: Option<Instant> = None;
    let mut inserted = 0u32;
    let mut quiet_since = Instant::now();

    let _ = spots::purge_spots(db, target.retention_hours).await;

    macro_rules! write_or_lost {
        ($data:expr) => {
            if let Err(e) = writer.write_all($data).await {
                return End::Lost {
                    message: friendly(&e),
                    was_logged_in: logged_in,
                };
            }
        };
    }
    macro_rules! log_in {
        () => {{
            logged_in = true;
            write_or_lost!(format!("{}\r\n", target.callsign).as_bytes());
            inner.set_status(status_for(ClusterState::Connected, target, None));
            if !queued.is_empty() {
                next_command_at = Some(Instant::now() + inner.timing.command_start_delay);
            }
        }};
    }

    loop {
        tokio::select! {
            read = reader.read(&mut chunk) => {
                let n = match read {
                    Ok(0) => return End::Lost {
                        message: "The node closed the connection".into(),
                        was_logged_in: logged_in,
                    },
                    Err(e) => return End::Lost { message: friendly(&e), was_logged_in: logged_in },
                    Ok(n) => n,
                };
                quiet_since = Instant::now();
                let (data, reply) = filter.feed(&chunk[..n]);
                if !reply.is_empty() {
                    write_or_lost!(&reply);
                }
                pending.extend_from_slice(&data);

                while let Some(pos) = pending.iter().position(|&b| b == b'\n') {
                    let raw: Vec<u8> = pending.drain(..=pos).collect();
                    let line = String::from_utf8_lossy(&raw).trim_end().to_owned();
                    if !logged_in && looks_like_login_prompt(&line) {
                        log_in!();
                    }
                    if line.is_empty() {
                        continue;
                    }
                    inner.bus.publish(ServerEvent::ClusterLine(ClusterLine { text: line.clone() }));
                    // Live spots, and the ones a node lists in answer to `sh/dx`.
                    if logged_in
                        && let Some(parsed) =
                            parse_spot_line(&line).or_else(|| parse_show_dx_line(&line))
                    {
                        match spots::insert_spot(db, &parsed).await {
                            Ok(Some(spot)) => {
                                let mut spot = [spot];
                                if let Err(e) = inner.dxcc.annotate(&mut spot).await {
                                    eprintln!("could not classify a spot: {e}");
                                }
                                let [spot] = spot;
                                inner.bus.publish(ServerEvent::Spot(Box::new(spot)));
                                inserted += 1;
                                if inserted.is_multiple_of(PURGE_EVERY) {
                                    let _ = spots::purge_spots(db, target.retention_hours).await;
                                }
                            }
                            Ok(None) => {}
                            Err(e) => eprintln!("could not store a spot: {e}"),
                        }
                    }
                }
                // A prompt such as `login: ` has no newline, so check what is waiting.
                if !logged_in && looks_like_login_prompt(&String::from_utf8_lossy(&pending)) {
                    pending.clear();
                    log_in!();
                }
                if pending.len() > MAX_LINE_BYTES {
                    pending.clear();
                }
            }
            command = rx.recv() => match command {
                None | Some(Command::Disconnect) => {
                    let _ = writer.write_all(b"bye\r\n").await;
                    return End::Stopped;
                }
                Some(Command::Connect(t)) => {
                    let _ = writer.write_all(b"bye\r\n").await;
                    return End::Switch(t);
                }
                Some(Command::Send(line)) => {
                    if logged_in {
                        write_or_lost!(format!("{line}\r\n").as_bytes());
                    }
                }
            },
            () = sleep_until(login_at), if !logged_in => {
                log_in!();
            }
            () = sleep_until(next_command_at.unwrap_or(login_at)), if next_command_at.is_some() => {
                if let Some(command) = queued.pop_front() {
                    write_or_lost!(format!("{command}\r\n").as_bytes());
                }
                next_command_at = (!queued.is_empty()).then(|| Instant::now() + inner.timing.command_gap);
            }
            () = sleep_until(quiet_since + inner.timing.keepalive) => {
                write_or_lost!(b"\r\n");
                quiet_since = Instant::now();
            }
        }
    }
}
