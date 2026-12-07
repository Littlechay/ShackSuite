use std::error::Error;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;

use shack_server::qrz::QrzUrls;
use shack_server::secrets::MachineKey;
use shack_server::{AppState, db};
use shackcore::DEFAULT_SERVER_PORT;
use utoipa::OpenApi;

/// Reads the listening port from `SHACK_SERVER_PORT`, falling back to the default.
fn configured_port() -> Result<u16, String> {
    match std::env::var("SHACK_SERVER_PORT") {
        Ok(value) => value
            .parse()
            .map_err(|_| format!("SHACK_SERVER_PORT must be a port number, got {value:?}")),
        Err(_) => Ok(DEFAULT_SERVER_PORT),
    }
}

/// Works out where the database file lives and makes sure its folder exists.
///
/// `SHACK_DB_PATH` wins if set; otherwise the file is `shack.db` in the per-user data folder
/// (for example `%APPDATA%\ShackSuite\data` on Windows).
fn configured_db_path() -> Result<PathBuf, Box<dyn Error>> {
    let path = match std::env::var_os("SHACK_DB_PATH") {
        Some(path) => PathBuf::from(path),
        None => {
            let dirs = directories::ProjectDirs::from("", "", "ShackSuite")
                .ok_or("could not determine a data folder; set SHACK_DB_PATH instead")?;
            dirs.data_dir().join("shack.db")
        }
    };
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("could not create the folder {}: {e}", parent.display()))?;
    }
    Ok(path)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    // `--print-openapi` writes the API description to stdout and exits, so the client's
    // TypeScript types can be generated without a running server or database.
    if std::env::args().any(|a| a == "--print-openapi") {
        println!(
            "{}",
            serde_json::to_string_pretty(&shack_server::ApiDoc::openapi())?
        );
        return Ok(());
    }

    let port = configured_port()?;
    let db_path = configured_db_path()?;

    let pool = db::open(&db_path)
        .await
        .map_err(|e| format!("could not open the database {}: {e}", db_path.display()))?;
    db::migrate(&pool)
        .await
        .map_err(|e| format!("could not migrate the database {}: {e}", db_path.display()))?;
    let version = db::schema_version(&pool).await?;
    println!(
        "Database ready at {} (schema version {version})",
        db_path.display()
    );

    // Stored passwords and API keys are sealed with a key kept next to the database.
    let key_path = db_path.with_file_name("machine.key");
    let key = MachineKey::load_or_create(&key_path)?;

    // Phase 1: bind to localhost only. Network exposure belongs to Phase 2
    // (see the project specification, Section 7).
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!("Shack Server listening on http://{addr}");

    // QRZ's addresses can be overridden, to test against a stand-in without an account.
    let mut qrz_urls = QrzUrls::default();
    if let Ok(url) = std::env::var("SHACK_QRZ_XML_URL") {
        qrz_urls.xml = url;
    }
    if let Ok(url) = std::env::var("SHACK_QRZ_LOGBOOK_URL") {
        qrz_urls.logbook = url;
    }
    // LoTW's too, for the same reason.
    let mut lotw_urls = shack_server::lotw::LotwUrls::default();
    if let Ok(url) = std::env::var("SHACK_LOTW_REPORT_URL") {
        lotw_urls.report = url;
    }
    let state = AppState::with_urls(pool, key, qrz_urls, lotw_urls);
    axum::serve(listener, shack_server::app(state))
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    println!("Shack Server stopped");
    Ok(())
}

/// Resolves when the server should stop: Ctrl+C, or, with `--with-parent` (as the Logbook
/// starts it), when the program that started it closes its end of standard input, which
/// happens however that program ends. Stopping this way lets everything the server started,
/// such as `rigctld`, be stopped with it.
async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    let parent_gone = async {
        if std::env::args().any(|a| a == "--with-parent") {
            use tokio::io::AsyncReadExt;
            let mut stdin = tokio::io::stdin();
            let mut buf = [0u8; 64];
            // Anything read is ignored; end of input (or an error) means the parent has gone.
            while matches!(stdin.read(&mut buf).await, Ok(n) if n > 0) {}
        } else {
            std::future::pending::<()>().await;
        }
    };
    tokio::select! {
        () = ctrl_c => {},
        () = parent_gone => {},
    }
}
