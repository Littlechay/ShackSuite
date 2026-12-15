//! Rig control through Hamlib's `rigctld`.
//!
//! The server is one client of `rigctld`; other programs (WS, set to Hamlib's "NET rigctl"
//! model at the same address) can be others, and `rigctld` takes turns between them. In
//! `managed` mode the server starts `rigctld` itself with the configured model and serial port
//! and stops it when the server stops; in `external` mode it uses one already running.
//!
//! One task ([`run`]) owns the connection. It reads the radio every `poll_ms` (frequency, mode,
//! PTT, VFO, and a meter: signal strength when receiving, power and SWR when transmitting),
//! pushes the state to clients as `rig_state` when it changes, and carries out commands
//! ([`Command`]) between reads, so a command never waits for more than one read.
//!
//! **PTT** from a client is a lease: `POST /rig/ptt {"on": true}` keys the radio for
//! [`PTT_LEASE`], and the client renews it while the key is held. If the renewals stop (the
//! window closed, the network dropped) the server unkeys the radio. Separately, no
//! transmission started here may last longer than `tx_timeout_s`. Neither applies to PTT
//! from another program, such as WS.
//!
//! **The radio's controls.** On connecting, the server asks `rigctld` to describe the radio
//! (`\dump_caps`) and works out which controls it has ([`RigFeatures`]): VFOs and split, RIT
//! and XIT, the noise blanker, preamp and the like, antennas, the antenna tuner, FM repeater
//! settings and the bands it transmits on. Clients show only those. A control is changed with
//! [`Command::Control`]; between the regular reads, the controls the radio can report are read
//! a few at a time, in turn, so a slow radio isn't swamped. Controls it can't report keep the
//! value last set here, marked as such.
//!
//! **Band switching** goes back to where the radio was last on that band (the band memory,
//! kept in the database as the radio moves about), or to a usual frequency the first time.
//! It tunes by frequency, so it works the same on every radio.
//!
//! **Extending it.** Anything that should retune the radio (a spot, and later Doppler
//! correction for satellites, which will retune every second or so) sends a [`Command`]
//! through [`Rig::command`]; the connection and its timing stay here. A further backend
//! (OmniRig, flrig) would replace the `rigctld` session behind the same commands.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use shackcore::pskreporter::iso_utc;
use shackcore::rig::{
    Reply, RigConnection, RigLink, RigModel, RigSettings, RigState, error_text, is_no_radio,
    is_unsupported, parse_model_list, parse_reply, rig_mode_for,
};
use shackcore::rigcaps::{
    ControlContext, ControlRequest, RigCaps, RigFeatures, band_default, control_commands,
    parse_dump_caps, read_setting, readers, settings_after,
};
use shackcore::spot::band_for_khz;
use sqlx::{Row, SqlitePool};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::process::{Child, Command as Process};
use tokio::sync::{Notify, mpsc, oneshot};
use tokio::time::{sleep, timeout};

use crate::events::{EventBus, ServerEvent};

/// How long one PTT request keys the radio unless renewed.
pub const PTT_LEASE: Duration = Duration::from_millis(3000);
/// How long to wait for one answer from `rigctld` (it retries a silent radio itself first).
const ANSWER_TIMEOUT: Duration = Duration::from_secs(12);
/// How long a managed `rigctld` has to start listening. Some radios take a while to open: the
/// K2's driver spends about ten seconds finding out which filters are fitted.
const START_TIMEOUT: Duration = Duration::from_secs(30);
/// How many of the radio's other controls (split, RIT, preamp…) to read after each regular
/// read. They are read in turn, so a radio with many takes a few reads to go round them all.
const CONTROLS_PER_READ: usize = 2;
/// How often the band memory is saved while the radio stays on one band.
const BAND_SAVE_EVERY: Duration = Duration::from_secs(15);

/// What a client can ask of the radio.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Go to a frequency, and optionally a rig mode (Hamlib's name: `USB`, `CW`, `PKTUSB`).
    Tune {
        freq_hz: u64,
        rig_mode: Option<String>,
    },
    /// Change only the mode; `passband_hz` 0 is the radio's usual width for it.
    Mode { rig_mode: String, passband_hz: i32 },
    /// Key (or unkey) the radio for a client. Keying lasts [`PTT_LEASE`] unless repeated.
    Ptt(bool),
    /// Change one of the radio's controls, or switch band (see [`ControlRequest`]).
    Control(ControlRequest),
}

struct Request {
    command: Command,
    done: oneshot::Sender<Result<(), String>>,
}

/// The radio. Cheap to clone.
#[derive(Clone)]
pub struct Rig {
    inner: Arc<Inner>,
}

struct Inner {
    db: SqlitePool,
    bus: EventBus,
    state: Mutex<RigState>,
    requests: mpsc::Sender<Request>,
    changed: Notify,
    models: tokio::sync::Mutex<Option<Vec<RigModel>>>,
    /// The connected radio's description, from `rigctld`.
    caps: Mutex<Option<RigCaps>>,
    /// Where Hamlib releases come from, and where they are installed.
    hamlib: Mutex<crate::hamlib::HamlibSource>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn now_iso() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    iso_utc(secs)
}

/// The settings, from the database.
pub async fn get_settings(pool: &SqlitePool) -> Result<RigSettings, sqlx::Error> {
    let r = sqlx::query(
        "SELECT enabled, connection, rigctld_path, model, serial_port, baud, extra_args, host, \
         port, poll_ms, tx_timeout_s, data_mode FROM rig_settings WHERE id = 1",
    )
    .fetch_one(pool)
    .await?;
    Ok(RigSettings {
        enabled: r.try_get::<i64, _>("enabled")? != 0,
        connection: RigConnection::parse(&r.try_get::<String, _>("connection")?),
        rigctld_path: r.try_get("rigctld_path")?,
        model: r.try_get::<i64, _>("model")? as u32,
        serial_port: r.try_get("serial_port")?,
        baud: r.try_get::<i64, _>("baud")? as u32,
        extra_args: r.try_get("extra_args")?,
        host: r.try_get("host")?,
        port: r.try_get::<i64, _>("port")? as u16,
        poll_ms: r.try_get::<i64, _>("poll_ms")? as u32,
        tx_timeout_s: r.try_get::<i64, _>("tx_timeout_s")? as u32,
        data_mode: r.try_get("data_mode")?,
    })
}

impl Rig {
    pub fn start(db: SqlitePool, bus: EventBus) -> Self {
        let (requests, received) = mpsc::channel(32);
        let inner = Arc::new(Inner {
            db,
            bus,
            state: Mutex::new(RigState::default()),
            requests,
            changed: Notify::new(),
            models: tokio::sync::Mutex::new(None),
            caps: Mutex::new(None),
            hamlib: Mutex::new(crate::hamlib::HamlibSource::default()),
        });
        tokio::spawn(run(inner.clone(), received));
        Self { inner }
    }

    pub fn state(&self) -> RigState {
        lock(&self.inner.state).clone()
    }

    pub fn db(&self) -> &SqlitePool {
        &self.inner.db
    }

    /// The connected radio's description from Hamlib, once connected.
    pub fn caps(&self) -> Option<RigCaps> {
        lock(&self.inner.caps).clone()
    }

    /// Where Hamlib releases are looked for and installed.
    pub fn hamlib_source(&self) -> crate::hamlib::HamlibSource {
        lock(&self.inner.hamlib).clone()
    }

    /// Changes where Hamlib releases are looked for and installed (tests use a stand-in).
    pub fn set_hamlib_source(&self, source: crate::hamlib::HamlibSource) {
        *lock(&self.inner.hamlib) = source;
    }

    /// Forgets the model list, after a different `rigctld` is chosen.
    pub async fn forget_models(&self) {
        *self.inner.models.lock().await = None;
    }

    /// Saves the settings and reconnects with them.
    pub async fn apply(&self, settings: &RigSettings) -> Result<(), sqlx::Error> {
        let before = get_settings(&self.inner.db).await?;
        if before.rigctld_path != settings.rigctld_path {
            self.forget_models().await;
        }
        sqlx::query(
            "UPDATE rig_settings SET enabled = ?, connection = ?, rigctld_path = ?, model = ?, \
             serial_port = ?, baud = ?, extra_args = ?, host = ?, port = ?, poll_ms = ?, \
             tx_timeout_s = ?, data_mode = ? WHERE id = 1",
        )
        .bind(i64::from(settings.enabled))
        .bind(settings.connection.as_str())
        .bind(&settings.rigctld_path)
        .bind(i64::from(settings.model))
        .bind(&settings.serial_port)
        .bind(i64::from(settings.baud))
        .bind(&settings.extra_args)
        .bind(&settings.host)
        .bind(i64::from(settings.port))
        .bind(i64::from(settings.poll_ms))
        .bind(i64::from(settings.tx_timeout_s))
        .bind(&settings.data_mode)
        .execute(&self.inner.db)
        .await?;
        self.inner.changed.notify_one();
        Ok(())
    }

    /// Carries out a command, waiting until the radio has had it.
    pub async fn command(&self, command: Command) -> Result<(), String> {
        let (done, result) = oneshot::channel();
        self.inner
            .requests
            .send(Request { command, done })
            .await
            .map_err(|_| "rig control has stopped".to_owned())?;
        result
            .await
            .map_err(|_| "rig control has stopped".to_owned())?
    }

    /// Tunes to a frequency, setting the mode that suits a log mode (`FT8`, `SSB`, `CW`) there.
    /// With no log mode, or one with no single rig mode, the mode is left alone.
    pub async fn tune(&self, freq_hz: u64, log_mode: Option<&str>) -> Result<(), String> {
        let data_mode = get_settings(&self.inner.db)
            .await
            .map_or_else(|_| "USB".to_owned(), |s| s.data_mode);
        let rig_mode = log_mode.and_then(|m| rig_mode_for(m, freq_hz, &data_mode));
        self.command(Command::Tune { freq_hz, rig_mode }).await
    }

    /// The radio models `rigctld` knows, from `rigctld -l`. Read once.
    pub async fn models(&self) -> Result<Vec<RigModel>, String> {
        let mut cache = self.inner.models.lock().await;
        if let Some(models) = cache.as_ref() {
            return Ok(models.clone());
        }
        let settings = get_settings(&self.inner.db)
            .await
            .map_err(|e| e.to_string())?;
        let path = self.rigctld_for(&settings).ok_or_else(not_found)?;
        let mut cmd = Process::new(&path);
        cmd.arg("-l").stdin(Stdio::null()).stderr(Stdio::null());
        hide_window(&mut cmd);
        let out = cmd
            .output()
            .await
            .map_err(|e| format!("couldn't run {}: {e}", path.display()))?;
        let models = parse_model_list(&String::from_utf8_lossy(&out.stdout));
        if models.is_empty() {
            return Err(format!("{} -l listed no models", path.display()));
        }
        *cache = Some(models.clone());
        Ok(models)
    }
}

impl Rig {
    /// The `rigctld` to use: as configured, else one the Shack Suite installed, else one on
    /// the PATH or in Hamlib's usual folders.
    pub fn rigctld_for(&self, settings: &RigSettings) -> Option<PathBuf> {
        if !settings.rigctld_path.trim().is_empty() {
            return find_rigctld(&settings.rigctld_path);
        }
        let dir = self.hamlib_source().dir;
        dir.as_deref()
            .and_then(crate::hamlib::newest_installed)
            .or_else(|| find_rigctld(""))
    }
}

fn not_found() -> String {
    "Hamlib's rigctld wasn't found. Install Hamlib from the radio settings (Hamlib), or give \
     rigctld's full path there"
        .to_owned()
}

/// `rigctld` as configured, or found on the PATH, or in Hamlib's usual Windows folders.
pub fn find_rigctld(configured: &str) -> Option<PathBuf> {
    let configured = configured.trim();
    if !configured.is_empty() {
        let p = PathBuf::from(configured);
        return p.is_file().then_some(p);
    }
    let names: &[&str] = if cfg!(windows) {
        &["rigctld.exe"]
    } else {
        &["rigctld"]
    };
    let on_path = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
        .unwrap_or_default();
    let mut places: Vec<PathBuf> = on_path;
    if cfg!(windows) {
        for root in ["C:\\Program Files", "C:\\Program Files (x86)"] {
            if let Ok(dirs) = std::fs::read_dir(root) {
                let mut found: Vec<PathBuf> = dirs
                    .flatten()
                    .map(|d| d.path())
                    .filter(|p| {
                        p.file_name()
                            .and_then(|n| n.to_str())
                            .is_some_and(|n| n.to_ascii_lowercase().starts_with("hamlib"))
                    })
                    .map(|p| p.join("bin"))
                    .collect();
                // The newest version first.
                found.sort();
                found.reverse();
                places.extend(found);
            }
        }
    }
    places
        .into_iter()
        .flat_map(|dir| names.iter().map(move |n| dir.join(n)))
        .find(|p| p.is_file())
}

#[cfg(windows)]
fn hide_window(cmd: &mut Process) {
    // CREATE_NO_WINDOW: no console window for rigctld.
    cmd.creation_flags(0x0800_0000);
}

#[cfg(not(windows))]
fn hide_window(_: &mut Process) {}

impl Inner {
    fn publish(&self, update: impl FnOnce(&mut RigState)) {
        let snapshot = {
            let mut state = lock(&self.state);
            let before = state.clone();
            update(&mut state);
            let mut compare = state.clone();
            compare.updated = before.updated.clone();
            if compare == before {
                return;
            }
            state.updated = Some(now_iso());
            state.clone()
        };
        self.bus.publish(ServerEvent::RigState(Box::new(snapshot)));
    }

    fn set_link(&self, link: RigLink, message: Option<String>) {
        self.publish(|s| {
            let keep_name = link != RigLink::Off;
            *s = RigState {
                link,
                message,
                model_name: if keep_name { s.model_name.take() } else { None },
                tx_timeout_s: s.tx_timeout_s,
                ..RigState::default()
            };
        });
    }
}

/// Answers every waiting request with an error (rig control off, or not connected).
fn refuse_waiting(received: &mut mpsc::Receiver<Request>, why: &str) {
    while let Ok(r) = received.try_recv() {
        let _ = r.done.send(Err(why.to_owned()));
    }
}

async fn run(inner: Arc<Inner>, mut received: mpsc::Receiver<Request>) {
    let mut wait = Duration::from_secs(2);
    loop {
        let settings = match get_settings(&inner.db).await {
            Ok(s) => s,
            Err(e) => {
                eprintln!("rig: could not read the settings: {e}");
                sleep(Duration::from_secs(5)).await;
                continue;
            }
        };
        lock(&inner.state).tx_timeout_s = settings.tx_timeout_s;
        if !settings.enabled {
            inner.set_link(RigLink::Off, None);
            loop {
                tokio::select! {
                    () = inner.changed.notified() => break,
                    Some(r) = received.recv() => {
                        let _ = r.done.send(Err("rig control is switched off".into()));
                    }
                }
            }
            continue;
        }

        inner.set_link(RigLink::Connecting, None);
        let model_name = model_name(&inner, &settings).await;
        inner.publish(|s| s.model_name = model_name);
        let outcome = tokio::select! {
            outcome = session(&inner, &settings, &mut received) => Some(outcome),
            () = inner.changed.notified() => None,
        };
        match outcome {
            None => wait = Duration::from_secs(2),
            Some(Ended { connected, why }) => {
                if connected {
                    wait = Duration::from_secs(2);
                }
                inner.set_link(RigLink::Retrying, Some(why.clone()));
                let deadline = sleep(wait);
                tokio::pin!(deadline);
                loop {
                    tokio::select! {
                        () = &mut deadline => break,
                        () = inner.changed.notified() => { wait = Duration::from_secs(2); break }
                        Some(r) = received.recv() => {
                            let _ = r.done.send(Err(format!("the radio isn't connected: {why}")));
                        }
                    }
                }
                wait = (wait * 2).min(Duration::from_secs(30));
            }
        }
    }
}

async fn model_name(inner: &Arc<Inner>, settings: &RigSettings) -> Option<String> {
    if settings.connection != RigConnection::Managed {
        return None;
    }
    let rig = Rig {
        inner: inner.clone(),
    };
    let models = rig.models().await.ok()?;
    models
        .into_iter()
        .find(|m| m.number == settings.model)
        .map(|m| format!("{} {}", m.maker, m.model))
}

struct Ended {
    connected: bool,
    why: String,
}

/// A started `rigctld`, with what it last wrote to its error output.
struct Managed {
    child: Child,
    errors: Arc<Mutex<Vec<String>>>,
}

impl Managed {
    fn last_error(&self) -> Option<String> {
        lock(&self.errors).last().cloned()
    }
}

async fn start_rigctld(inner: &Arc<Inner>, settings: &RigSettings) -> Result<Managed, String> {
    let rig = Rig {
        inner: inner.clone(),
    };
    let path = rig.rigctld_for(settings).ok_or_else(not_found)?;
    let mut cmd = Process::new(&path);
    cmd.arg("-m").arg(settings.model.to_string());
    if !settings.serial_port.is_empty() {
        cmd.arg("-r").arg(&settings.serial_port);
    }
    if settings.baud > 0 {
        cmd.arg("-s").arg(settings.baud.to_string());
    }
    cmd.arg("-t").arg(settings.port.to_string());
    cmd.arg("-T").arg(&settings.host);
    cmd.args(settings.extra_args.split_whitespace());
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    hide_window(&mut cmd);
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("couldn't start {}: {e}", path.display()))?;
    let errors = Arc::new(Mutex::new(Vec::new()));
    if let Some(stderr) = child.stderr.take() {
        let errors = errors.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let line = line.trim().to_owned();
                if line.is_empty() {
                    continue;
                }
                let mut kept = lock(&errors);
                kept.push(line);
                if kept.len() > 20 {
                    kept.remove(0);
                }
            }
        });
    }
    Ok(Managed { child, errors })
}

/// One connection to `rigctld`, one command and answer at a time.
struct Session {
    reader: BufReader<OwnedReadHalf>,
    writer: OwnedWriteHalf,
}

impl Session {
    async fn ask(&mut self, command: &str) -> Result<Reply, String> {
        let lines = self.ask_lines(command).await?;
        parse_reply(&lines)
    }

    /// The answer's lines as they came, the echoed command first and `RPRT` last.
    async fn ask_lines(&mut self, command: &str) -> Result<Vec<String>, String> {
        self.writer
            .write_all(format!("+\\{command}\n").as_bytes())
            .await
            .map_err(|e| format!("lost the connection to rigctld: {e}"))?;
        let mut lines = Vec::new();
        timeout(ANSWER_TIMEOUT, async {
            loop {
                let mut line = String::new();
                if self
                    .reader
                    .read_line(&mut line)
                    .await
                    .map_err(|e| e.to_string())?
                    == 0
                {
                    return Err("rigctld closed the connection".to_owned());
                }
                let line = line.trim_end().to_owned();
                let done = line.starts_with("RPRT");
                lines.push(line);
                if done {
                    return Ok(());
                }
            }
        })
        .await
        .map_err(|_| "rigctld didn't answer".to_owned())??;
        Ok(lines)
    }
}

async fn connect(settings: &RigSettings, managed: &mut Option<Managed>) -> Result<Session, String> {
    let address = format!("{}:{}", settings.host, settings.port);
    let started = Instant::now();
    loop {
        match TcpStream::connect(&address).await {
            Ok(stream) => {
                let _ = stream.set_nodelay(true);
                let (read, writer) = stream.into_split();
                return Ok(Session {
                    reader: BufReader::new(read),
                    writer,
                });
            }
            Err(e) => {
                if let Some(m) = managed.as_mut() {
                    if let Ok(Some(status)) = m.child.try_wait() {
                        let said = m.last_error().unwrap_or_else(|| status.to_string());
                        return Err(format!("rigctld stopped: {said}"));
                    }
                    if started.elapsed() < START_TIMEOUT {
                        sleep(Duration::from_millis(200)).await;
                        continue;
                    }
                }
                return Err(format!("couldn't reach rigctld at {address}: {e}"));
            }
        }
    }
}

/// Our own keying of the radio, for the lease and the time-out.
#[derive(Default)]
struct Keyed {
    /// When the current lease runs out.
    until: Option<Instant>,
    /// When this transmission started.
    since: Option<Instant>,
    /// The last transmission was cut off by the time-out: keying again needs the key let go
    /// first, so a key held down (or stuck) can't simply carry on transmitting.
    timed_out: bool,
}

async fn session(
    inner: &Arc<Inner>,
    settings: &RigSettings,
    received: &mut mpsc::Receiver<Request>,
) -> Ended {
    let mut managed = None;
    if settings.connection == RigConnection::Managed {
        match start_rigctld(inner, settings).await {
            Ok(m) => managed = Some(m),
            Err(why) => {
                return Ended {
                    connected: false,
                    why,
                };
            }
        }
    }
    let mut rig = match connect(settings, &mut managed).await {
        Ok(s) => s,
        Err(why) => {
            return Ended {
                connected: false,
                why,
            };
        }
    };
    refuse_waiting(received, "the radio was reconnecting; try again");

    let mut tracker = match describe(inner, &mut rig).await {
        Ok(t) => t,
        Err(why) => {
            return Ended {
                connected: false,
                why,
            };
        }
    };
    tracker.bands = load_band_memory(&inner.db).await;

    let mut unsupported: HashSet<&'static str> = HashSet::new();
    let mut keyed = Keyed::default();
    let mut connected = false;
    let mut poll = tokio::time::interval(Duration::from_millis(u64::from(settings.poll_ms)));
    poll.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut watch = tokio::time::interval(Duration::from_millis(250));
    let timeout_after = Duration::from_secs(u64::from(settings.tx_timeout_s));

    let result = loop {
        let result = tokio::select! {
            biased;
            Some(r) = received.recv() => {
                let outcome = match &r.command {
                    Command::Control(req) => {
                        control(inner, &mut rig, &mut tracker, &settings.data_mode, req).await
                    }
                    command => execute(&mut rig, command, &mut keyed).await,
                };
                let failed = outcome.as_ref().err().cloned();
                let _ = r.done.send(outcome.map_err(|e| e.message()));
                match failed {
                    Some(Failure::Link(why)) => Err(why),
                    _ => {
                        // Show the result at once rather than at the next read.
                        read(inner, &mut rig, &mut unsupported, &keyed, &mut tracker, false).await
                    }
                }
            }
            _ = watch.tick() => {
                let lapsed = keyed.until.is_some_and(|u| Instant::now() > u);
                let too_long = keyed.since.is_some_and(|s| s.elapsed() > timeout_after);
                if keyed.since.is_some() && (lapsed || too_long) {
                    let why = if too_long {
                        format!(
                            "Transmit time-out: PTT released after {} s",
                            settings.tx_timeout_s
                        )
                    } else {
                        "PTT released: the key stopped being held (window closed or connection lost)"
                            .to_owned()
                    };
                    keyed = Keyed {
                        timed_out: too_long,
                        ..Keyed::default()
                    };
                    match rig.ask("set_ptt 0").await {
                        Ok(_) => {
                            inner.publish(|s| {
                                s.message = Some(why);
                                s.ptt = false;
                            });
                            Ok(())
                        }
                        Err(e) => Err(e),
                    }
                } else {
                    Ok(())
                }
            }
            _ = poll.tick() => read(inner, &mut rig, &mut unsupported, &keyed, &mut tracker, true).await,
        };
        match result {
            Ok(()) => {
                if !connected && lock(&inner.state).link == RigLink::Connected {
                    connected = true;
                }
            }
            Err(why) => {
                let why = match managed.as_ref().and_then(Managed::last_error) {
                    Some(said) => format!("{why} (rigctld said: {said})"),
                    None => why,
                };
                break Ended { connected, why };
            }
        }
    };
    save_band_memory(&inner.db, &mut tracker).await;
    result
}

/// What the session knows of the radio's controls, and the band memory.
#[derive(Default)]
struct Tracker {
    features: Option<RigFeatures>,
    /// The controls the radio reports, as (id, command), read in turn.
    readers: Vec<(String, String)>,
    next: usize,
    /// Where the radio was last on each band: frequency and mode.
    bands: HashMap<String, (u64, Option<String>)>,
    /// Bands whose memory has changed since it was saved.
    dirty: HashSet<String>,
    /// The band the radio was last seen on.
    band: Option<String>,
    saved: Option<Instant>,
}

/// Asks `rigctld` to describe the radio, and publishes the controls it has. A `rigctld` that
/// can't (a much older Hamlib, or another program standing in for it) leaves only the basic
/// controls.
async fn describe(inner: &Arc<Inner>, rig: &mut Session) -> Result<Tracker, String> {
    let lines = rig.ask_lines("dump_caps").await?;
    let ok = parse_reply(&lines).is_ok_and(|r| r.ok());
    let body = if ok && lines.len() > 2 {
        lines[1..lines.len() - 1].join("\n")
    } else {
        String::new()
    };
    let caps = parse_dump_caps(&body);
    if caps.model_name.is_empty() && caps.can.is_empty() {
        *lock(&inner.caps) = None;
        inner.publish(|s| {
            s.features = None;
            s.hamlib_version = None;
        });
        return Ok(Tracker::default());
    }
    let features = RigFeatures::from_caps(&caps);
    let version = hamlib_version(&caps.hamlib_version);
    let name = format!("{} {}", caps.mfg_name, caps.model_name)
        .trim()
        .to_owned();
    *lock(&inner.caps) = Some(caps);
    inner.publish(|s| {
        s.features = Some(features.clone());
        s.hamlib_version = version;
        s.controls.clear();
        if s.model_name.is_none() && !name.is_empty() {
            s.model_name = Some(name);
        }
    });
    Ok(Tracker {
        readers: readers(&features),
        features: Some(features),
        ..Tracker::default()
    })
}

/// `Hamlib 4.7.2 from indeterminate source revision. 64-bit` → `4.7.2`.
pub fn hamlib_version(text: &str) -> Option<String> {
    let mut words = text.split_whitespace();
    while let Some(w) = words.next() {
        if w.eq_ignore_ascii_case("hamlib") {
            return words
                .next()
                .filter(|v| v.starts_with(|c: char| c.is_ascii_digit()))
                .map(str::to_owned);
        }
    }
    None
}

async fn load_band_memory(db: &SqlitePool) -> HashMap<String, (u64, Option<String>)> {
    sqlx::query("SELECT band, freq_hz, rig_mode FROM rig_band_memory")
        .fetch_all(db)
        .await
        .unwrap_or_default()
        .into_iter()
        .filter_map(|r| {
            Some((
                r.try_get::<String, _>("band").ok()?,
                (
                    r.try_get::<i64, _>("freq_hz").ok()? as u64,
                    r.try_get::<Option<String>, _>("rig_mode").ok()?,
                ),
            ))
        })
        .collect()
}

async fn save_band_memory(db: &SqlitePool, tracker: &mut Tracker) {
    let now = now_iso();
    for band in std::mem::take(&mut tracker.dirty) {
        let Some((freq, mode)) = tracker.bands.get(&band) else {
            continue;
        };
        let saved = sqlx::query(
            "INSERT INTO rig_band_memory (band, freq_hz, rig_mode, updated) VALUES (?, ?, ?, ?) \
             ON CONFLICT (band) DO UPDATE SET freq_hz = excluded.freq_hz, \
             rig_mode = excluded.rig_mode, updated = excluded.updated",
        )
        .bind(&band)
        .bind(*freq as i64)
        .bind(mode)
        .bind(&now)
        .execute(db)
        .await;
        if let Err(e) = saved {
            eprintln!("rig: couldn't save the band memory: {e}");
        }
    }
    tracker.saved = Some(Instant::now());
}

#[derive(Clone)]
enum Failure {
    /// The radio refused or failed the command; the connection is fine.
    Radio(String),
    /// The connection to `rigctld` failed.
    Link(String),
}

impl Failure {
    fn message(self) -> String {
        match self {
            Self::Radio(m) | Self::Link(m) => m,
        }
    }
}

async fn checked(rig: &mut Session, command: &str) -> Result<Reply, Failure> {
    let reply = rig.ask(command).await.map_err(Failure::Link)?;
    if reply.ok() {
        Ok(reply)
    } else {
        Err(Failure::Radio(format!(
            "the radio refused \"{command}\": {}",
            error_text(reply.code)
        )))
    }
}

async fn execute(rig: &mut Session, command: &Command, keyed: &mut Keyed) -> Result<(), Failure> {
    match command {
        Command::Tune { freq_hz, rig_mode } => {
            checked(rig, &format!("set_freq {freq_hz}")).await?;
            if let Some(mode) = rig_mode {
                let current = rig.ask("get_mode").await.map_err(Failure::Link)?;
                if current
                    .get("Mode")
                    .is_none_or(|m| !m.eq_ignore_ascii_case(mode))
                {
                    checked(rig, &format!("set_mode {mode} 0")).await?;
                }
            }
            Ok(())
        }
        Command::Mode {
            rig_mode,
            passband_hz,
        } => checked(rig, &format!("set_mode {rig_mode} {passband_hz}"))
            .await
            .map(|_| ()),
        Command::Ptt(on) => {
            if *on {
                if keyed.timed_out {
                    return Err(Failure::Radio(
                        "transmit time-out: let go of the key before transmitting again".into(),
                    ));
                }
                if keyed.since.is_none() {
                    checked(rig, "set_ptt 1").await?;
                    keyed.since = Some(Instant::now());
                }
                keyed.until = Some(Instant::now() + PTT_LEASE);
            } else {
                *keyed = Keyed::default();
                checked(rig, "set_ptt 0").await?;
            }
            Ok(())
        }
        // Handled by `control`, which needs the radio's description.
        Command::Control(_) => Err(Failure::Radio("internal error: control not routed".into())),
    }
}

/// Changes one control (or the band), then reads back what the radio can report of it.
async fn control(
    inner: &Arc<Inner>,
    rig: &mut Session,
    tracker: &mut Tracker,
    data_mode: &str,
    req: &ControlRequest,
) -> Result<(), Failure> {
    let cx = {
        let s = lock(&inner.state);
        let known = |id: &str| s.controls.get(id).and_then(|c| c.value).map(|v| v != 0.0);
        ControlContext {
            freq_hz: s.freq_hz,
            vfo: s.vfo.clone(),
            rit_on: known("rit_on"),
            xit_on: known("xit_on"),
        }
    };
    if req.id == "band" {
        return switch_band(inner, rig, tracker, data_mode, req, &cx).await;
    }
    let features = tracker.features.as_ref().ok_or_else(|| {
        Failure::Radio(
            "the radio's controls aren't known: rigctld didn't describe the radio".into(),
        )
    })?;
    let commands = control_commands(req, features, &cx).map_err(Failure::Radio)?;
    for command in &commands {
        checked(rig, command).await?;
    }
    let remembered = settings_after(req, &cx);
    inner.publish(|s| {
        for (id, setting) in remembered {
            s.controls.insert(id, setting);
        }
    });
    // Read back at once what the radio reports of this control.
    let base = req.id.split('_').next().unwrap_or(&req.id).to_owned();
    let wanted: Vec<usize> = tracker
        .readers
        .iter()
        .enumerate()
        .filter(|(_, (id, _))| *id == req.id || (!req.id.contains('.') && id.starts_with(&base)))
        .map(|(i, _)| i)
        .collect();
    for i in wanted {
        read_control(inner, rig, tracker, i)
            .await
            .map_err(Failure::Link)?;
    }
    Ok(())
}

/// Goes to a band: where the radio was last on it, or a usual frequency there.
async fn switch_band(
    inner: &Arc<Inner>,
    rig: &mut Session,
    tracker: &mut Tracker,
    data_mode: &str,
    req: &ControlRequest,
    cx: &ControlContext,
) -> Result<(), Failure> {
    let band = req
        .text
        .as_deref()
        .map(str::trim)
        .filter(|b| !b.is_empty())
        .ok_or_else(|| Failure::Radio("band needs a band, such as 20m".into()))?
        .to_ascii_lowercase();
    if let Some(f) = &tracker.features
        && !f.bands.is_empty()
        && !f.bands.contains(&band)
    {
        return Err(Failure::Radio(format!(
            "this radio doesn't transmit on {band}"
        )));
    }
    let (freq_hz, rig_mode) = match tracker.bands.get(&band) {
        Some((f, m)) => (*f, m.clone()),
        None => {
            let (f, m) = band_default(&band)
                .ok_or_else(|| Failure::Radio(format!("{band} isn't a band I know")))?;
            // The usual mode there, or for a data mode remembered nowhere, the data mode.
            let m = if m.is_empty() { data_mode } else { m };
            (f, Some(m.to_owned()))
        }
    };
    // Only a mode the radio has.
    let rig_mode = rig_mode.filter(|m| {
        tracker
            .features
            .as_ref()
            .is_none_or(|f| f.modes.is_empty() || f.modes.iter().any(|x| x == m))
    });
    // Remember where the radio is now before leaving.
    save_band_memory(&inner.db, tracker).await;
    let _ = cx;
    execute(
        rig,
        &Command::Tune { freq_hz, rig_mode },
        &mut Keyed::default(),
    )
    .await
}

/// Reads one of the radio's other controls. A control the radio turns out not to report is
/// dropped from the reading, keeping what was set here.
async fn read_control(
    inner: &Arc<Inner>,
    rig: &mut Session,
    tracker: &mut Tracker,
    index: usize,
) -> Result<(), String> {
    let Some((id, command)) = tracker.readers.get(index).cloned() else {
        return Ok(());
    };
    let reply = rig.ask(&command).await?;
    if reply.ok() {
        let got = read_setting(&id, &reply);
        inner.publish(|s| {
            for (id, setting) in got {
                s.controls.insert(id, setting);
            }
        });
    } else if is_unsupported(reply.code) || reply.code == -1 {
        tracker.readers.remove(index);
        if tracker.next > index {
            tracker.next -= 1;
        }
    }
    Ok(())
}

/// Reads the radio and publishes what changed. Errors are connection failures only; a radio
/// that doesn't answer is reported as [`RigLink::NoRadio`] and read again next time. With
/// `others`, a few of the radio's other controls are read too, in turn, unless transmitting.
async fn read(
    inner: &Arc<Inner>,
    rig: &mut Session,
    unsupported: &mut HashSet<&'static str>,
    keyed: &Keyed,
    tracker: &mut Tracker,
    others: bool,
) -> Result<(), String> {
    let freq = rig.ask("get_freq").await?;
    if !freq.ok() {
        let why = error_text(freq.code).to_owned();
        let link = if is_no_radio(freq.code) {
            RigLink::NoRadio
        } else {
            RigLink::Connected
        };
        inner.publish(|s| {
            s.link = link;
            s.message = Some(format!("The radio isn't answering: {why}"));
        });
        return Ok(());
    }
    let freq_hz = freq
        .get("Frequency")
        .and_then(|f| f.parse::<f64>().ok())
        .map(|f| f.round() as u64);
    let mode = rig.ask("get_mode").await?;

    // A feature the radio lacks is asked about once.
    async fn optional(
        rig: &mut Session,
        unsupported: &mut HashSet<&'static str>,
        command: &'static str,
    ) -> Result<Option<Reply>, String> {
        if unsupported.contains(command) {
            return Ok(None);
        }
        let reply = rig.ask(command).await?;
        // Drivers answer a level they don't have with "invalid parameter" (the FT-857 does
        // for RFPOWER_METER, SWR and ALC), which for a fixed level name means the same.
        if is_unsupported(reply.code) || (command.starts_with("get_level") && reply.code == -1) {
            unsupported.insert(command);
        }
        Ok(reply.ok().then_some(reply))
    }
    let ptt = optional(rig, unsupported, "get_ptt")
        .await?
        .and_then(|r| r.get("PTT").map(|p| p != "0"))
        .unwrap_or(keyed.since.is_some());
    let vfo = optional(rig, unsupported, "get_vfo").await?;
    let level = |r: Option<Reply>| r.and_then(|r| r.value().and_then(|v| v.parse::<f32>().ok()));
    let (strength, power, power_w, swr, alc) = if ptt {
        let power = level(optional(rig, unsupported, "get_level RFPOWER_METER").await?);
        // Radios without a power fraction may still give watts (the FT-857 does).
        let power_w = if power.is_none() {
            level(optional(rig, unsupported, "get_level RFPOWER_METER_WATTS").await?)
        } else {
            None
        };
        (
            None,
            power,
            power_w,
            level(optional(rig, unsupported, "get_level SWR").await?),
            level(optional(rig, unsupported, "get_level ALC").await?),
        )
    } else {
        (
            level(optional(rig, unsupported, "get_level STRENGTH").await?),
            None,
            None,
            None,
            None,
        )
    };

    inner.publish(|s| {
        if s.link != RigLink::Connected
            || s.message
                .as_deref()
                .is_some_and(|m| m.starts_with("The radio isn't"))
        {
            s.message = None;
        }
        s.link = RigLink::Connected;
        s.freq_hz = freq_hz;
        s.band = freq_hz
            .and_then(|f| band_for_khz(f as f64 / 1000.0))
            .map(str::to_owned);
        s.rig_mode = mode
            .get("Mode")
            .map(str::to_owned)
            .filter(|m| !m.is_empty());
        s.passband_hz = mode
            .get("Passband")
            .and_then(|p| p.parse().ok())
            .filter(|&p: &u32| p > 0);
        s.vfo = vfo.and_then(|v| v.get("VFO").map(str::to_owned));
        s.ptt = ptt;
        s.strength_db = strength.map(|v| v.round() as i32);
        // Hamlib gives power as 0 to 1, but some drivers give watts: only fractions are kept.
        s.power = power.filter(|p| (0.0..=1.0).contains(p));
        s.power_w = power_w.filter(|&w| w > 0.0 && w < 5000.0);
        s.swr = swr.filter(|&s| s >= 1.0);
        s.alc = alc.filter(|a| (0.0..=1.0).contains(a));
    });

    // The band memory: where the radio is on this band, saved on leaving it and now and then.
    let band = freq_hz.and_then(|f| band_for_khz(f as f64 / 1000.0));
    if let (Some(band), Some(freq)) = (band, freq_hz) {
        let rig_mode = mode
            .get("Mode")
            .filter(|m| !m.is_empty())
            .map(str::to_owned);
        let entry = (freq, rig_mode);
        if tracker.bands.get(band) != Some(&entry) {
            tracker.bands.insert(band.to_owned(), entry);
            tracker.dirty.insert(band.to_owned());
        }
        let left = tracker.band.as_deref().is_some_and(|b| b != band);
        tracker.band = Some(band.to_owned());
        let due = tracker.saved.is_none_or(|t| t.elapsed() > BAND_SAVE_EVERY);
        if !tracker.dirty.is_empty() && (left || due) {
            save_band_memory(&inner.db, tracker).await;
        }
    }

    if others && !ptt && !tracker.readers.is_empty() {
        for _ in 0..CONTROLS_PER_READ.min(tracker.readers.len()) {
            if tracker.readers.is_empty() {
                break;
            }
            let index = tracker.next % tracker.readers.len();
            tracker.next = index + 1;
            read_control(inner, rig, tracker, index).await?;
        }
    }
    Ok(())
}
