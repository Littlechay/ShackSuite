//! Running the Shack Server that the Shack Suite package installs beside the Logbook.
//!
//! The server is started with `--with-parent` and a pipe on its standard input. Closing the
//! pipe (which also happens when the Logbook ends any other way, even if it crashes) tells
//! the server to stop cleanly, taking `rigctld` with it. If it hasn't gone after a few
//! seconds it is killed.

use std::io::Write;
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The server's port: the same rule as the server itself.
fn port() -> u16 {
    std::env::var("SHACK_SERVER_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8731)
}

/// The server program beside this one, if this package has one.
fn bundled() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let name = if cfg!(windows) {
        "shack-server.exe"
    } else {
        "shack-server"
    };
    let path = dir.join(name);
    path.is_file().then_some(path)
}

/// Whether something is already listening where the server would.
fn running() -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port()));
    TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_ok()
}

/// Where the server's messages go: `server.log` beside its database.
fn log_file() -> Option<std::fs::File> {
    let dir = match std::env::var_os("SHACK_DB_PATH") {
        Some(db) => PathBuf::from(db).parent()?.to_path_buf(),
        None => directories::ProjectDirs::from("", "", "ShackSuite")?
            .data_dir()
            .to_path_buf(),
    };
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join("server.log");
    // Keep the log from growing without end: start afresh once it passes 5 MB.
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 5 * 1024 * 1024) {
        let _ = std::fs::rename(&path, dir.join("server.old.log"));
    }
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .ok()
}

/// The server this Logbook started, if it started one.
pub struct Started(Mutex<Option<Child>>);

/// Starts the bundled server when there is one and no server is running yet.
pub fn start_bundled() -> Started {
    let child = bundled().filter(|_| !running()).and_then(|path| {
        let mut command = Command::new(&path);
        command.arg("--with-parent").stdin(Stdio::piped());
        match log_file() {
            Some(log) => {
                let mut out = log;
                let _ = writeln!(out, "--- started by the Logbook ---");
                if let Ok(err) = out.try_clone() {
                    command.stderr(err);
                }
                command.stdout(out);
            }
            None => {
                command.stdout(Stdio::null()).stderr(Stdio::null());
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        command.spawn().ok()
    });
    if child.is_some() {
        // Give it a moment to open its port, so the Logbook's first request finds it.
        let until = Instant::now() + Duration::from_secs(5);
        while Instant::now() < until && !running() {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    Started(Mutex::new(child))
}

/// Stops the server this Logbook started: asks it to stop, then makes sure.
pub fn stop(started: &Started) {
    let Some(mut child) = started.0.lock().ok().and_then(|mut c| c.take()) else {
        return;
    };
    drop(child.stdin.take());
    let until = Instant::now() + Duration::from_secs(5);
    while Instant::now() < until {
        if matches!(child.try_wait(), Ok(Some(_))) {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = child.kill();
    let _ = child.wait();
}
