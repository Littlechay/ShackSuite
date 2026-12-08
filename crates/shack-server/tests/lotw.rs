//! Logbook of the World: confirmation downloads against a stand-in for LoTW, and uploads
//! through a stand-in for TQSL.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::{
    Router,
    body::Body,
    extract::{Query, State},
    http::{Request, StatusCode},
    routing::get,
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use shack_server::lotw::LotwUrls;
use shack_server::qrz::QrzUrls;
use shack_server::secrets::MachineKey;
use shack_server::{AppState, db};
use tower::ServiceExt;

#[derive(Default)]
struct Fake {
    /// The query of each request.
    queries: Vec<HashMap<String, String>>,
    /// How many more requests to answer with 503, as LoTW does when it is overloaded.
    busy: usize,
}

type Shared = Arc<Mutex<Fake>>;

/// Two confirmations: one of a QSO in the log (logged as FT4, which LoTW calls MFSK), one of a
/// QSO that isn't.
const REPORT: &str = "ARRL Logbook of the World Status Report\n\
    <PROGRAMID:4>LoTW\n<APP_LoTW_LASTQSL:19>2026-12-07 08:15:02\n<eoh>\n\
    <STATION_CALLSIGN:6>ZL1OSC<CALL:4>K3RH<BAND:3>40M<MODE:4>MFSK<APP_LoTW_MODEGROUP:4>DATA\
    <QSO_DATE:8>20261207<TIME_ON:6>074700<QSL_RCVD:1>Y<QSLRDATE:8>20261207<DXCC:3>291\
    <CONT:2>NA<CQZ:2>05<ITUZ:2>08<GRIDSQUARE:4>FN20<STATE:2>PA<eor>\n\
    <STATION_CALLSIGN:6>ZL1OSC<CALL:5>JA1AA<BAND:3>20M<MODE:2>CW<APP_LoTW_MODEGROUP:2>CW\
    <QSO_DATE:8>20261201<TIME_ON:4>1000<QSL_RCVD:1>Y<QSLRDATE:8>20261205<eor>\n\
    <APP_LoTW_EOF>\n";

async fn report(
    State(fake): State<Shared>,
    Query(q): Query<HashMap<String, String>>,
) -> (StatusCode, String) {
    {
        let mut fake = fake.lock().unwrap();
        if fake.busy > 0 {
            fake.busy -= 1;
            fake.queries.push(q);
            return (StatusCode::SERVICE_UNAVAILABLE, "busy".into());
        }
    }
    (StatusCode::OK, answer(&fake, &q))
}

fn answer(fake: &Shared, q: &HashMap<String, String>) -> String {
    let ok = q.get("login").map(String::as_str) == Some("zl1osc")
        && q.get("password").map(String::as_str) == Some("right");
    fake.lock().unwrap().queries.push(q.clone());
    if !ok {
        return "<html><body>Username/password incorrect</body></html>".into();
    }
    if q.get("qso_query").map(String::as_str) != Some("1") {
        return "<PROGRAMID:4>LoTW\n<eoh>\n".into();
    }
    REPORT.into()
}

async fn new_app() -> (Router, Shared, sqlx::SqlitePool) {
    let fake: Shared = Arc::default();
    let router = Router::new()
        .route("/lotwreport.adi", get(report))
        .with_state(fake.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    let state = AppState::with_urls(
        pool.clone(),
        MachineKey::ephemeral(),
        QrzUrls::default(),
        LotwUrls {
            report: format!("http://{addr}/lotwreport.adi"),
            busy_retries: vec![std::time::Duration::from_millis(10); 2],
        },
    );
    (shack_server::app(state), fake, pool)
}

async fn send(app: &Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let body = body.map_or_else(Body::empty, |b| Body::from(b.to_string()));
    let mut request = Request::builder().method(method).uri(uri);
    if method != "GET" {
        request = request.header("content-type", "application/json");
    }
    let response = app
        .clone()
        .oneshot(request.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn log_k3rh(app: &Router) -> i64 {
    let (status, body) = send(
        app,
        "POST",
        "/api/v1/qsos",
        Some(
            json!({"callsign": "K3RH", "qso_date": "2026-12-07", "time_on": "07:46:30",
                    "band": "40m", "freq": 7.0475, "mode": "MFSK", "submode": "FT4",
                    "station_callsign": "ZL1OSC"}),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body["id"].as_i64().unwrap()
}

#[tokio::test]
async fn settings_keep_passwords_secret() {
    let (app, _, _) = new_app().await;
    let (status, body) = send(
        &app,
        "PUT",
        "/api/v1/lotw/settings",
        Some(json!({"username": "zl1osc", "password": "right", "station_location": "Home"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["has_password"], true);
    assert!(body.get("password").is_none());
    // Left out, the password is kept.
    let (_, body) = send(
        &app,
        "PUT",
        "/api/v1/lotw/settings",
        Some(json!({"username": "zl1osc", "station_location": "Home", "auto_upload": true})),
    )
    .await;
    assert_eq!(body["has_password"], true);
    assert!(body["upload_since"].is_string(), "upload starts from today");
    let (status, _) = send(
        &app,
        "PUT",
        "/api/v1/lotw/settings",
        Some(json!({"username": "zl1osc", "auto_upload": true})),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::CONFLICT,
        "upload needs a station location"
    );
}

#[tokio::test]
async fn download_confirms_matching_qsos_and_adds_details() {
    let (app, fake, _) = new_app().await;
    let id = log_k3rh(&app).await;
    send(
        &app,
        "PUT",
        "/api/v1/lotw/settings",
        Some(json!({"username": "zl1osc", "password": "right"})),
    )
    .await;
    let (status, body) = send(&app, "POST", "/api/v1/lotw/download", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["records"], 2);
    assert_eq!(body["confirmed"], 1);
    assert_eq!(body["not_in_log"], 1);
    assert_eq!(body["new"][0]["callsign"], "K3RH");
    assert_eq!(body["unmatched"][0], "JA1AA 20m CW 2026-12-01 10:00");

    let (_, q) = send(&app, "GET", &format!("/api/v1/qsos/{id}"), None).await;
    assert_eq!(q["lotw_qsl_rcvd"], "Y");
    assert_eq!(q["lotw_rcvd_date"], "2026-12-07");
    assert_eq!(q["lotw_qsl_sent"], "Y");
    assert_eq!(q["grid"], "FN20");
    assert_eq!(q["state"], "PA");
    assert_eq!(q["dxcc"], 291);
    assert_eq!(q["extra_fields"]["CQZ"], "05");

    // The first run asks for everything; the next asks from LoTW's last QSL date, and finds
    // nothing new to mark.
    let (_, body) = send(&app, "POST", "/api/v1/lotw/download", None).await;
    assert_eq!(body["confirmed"], 0);
    assert_eq!(body["already"], 1);
    let queries = fake.lock().unwrap().queries.clone();
    assert_eq!(queries[0]["qso_qslsince"], "1945-01-01");
    assert_eq!(queries[1]["qso_qslsince"], "2026-12-07 08:15:02");

    let (_, status) = send(&app, "GET", "/api/v1/lotw/status", None).await;
    assert_eq!(status["confirmed"], 1);
    assert_eq!(status["last_download"]["confirmed"], 0);
    assert_eq!(status["last_qsl"], "2026-12-07 08:15:02");
}

#[tokio::test]
async fn a_wrong_password_is_reported() {
    let (app, _, _) = new_app().await;
    send(
        &app,
        "PUT",
        "/api/v1/lotw/settings",
        Some(json!({"username": "zl1osc", "password": "wrong"})),
    )
    .await;
    let (status, body) = send(&app, "POST", "/api/v1/lotw/download", None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(
        body["error"].as_str().unwrap().contains("password"),
        "{body}"
    );
    let (_, status) = send(&app, "GET", "/api/v1/lotw/status", None).await;
    assert!(status["last_error"].as_str().unwrap().contains("password"));

    let (_, body) = send(&app, "POST", "/api/v1/lotw/test", None).await;
    assert_eq!(body["login_ok"], false);
}

#[tokio::test]
async fn the_login_can_be_tested() {
    let (app, _, _) = new_app().await;
    send(
        &app,
        "PUT",
        "/api/v1/lotw/settings",
        Some(json!({"username": "zl1osc", "password": "right", "tqsl_path": "/nonexistent/tqsl"})),
    )
    .await;
    let (_, body) = send(&app, "POST", "/api/v1/lotw/test", None).await;
    assert_eq!(body["login_ok"], true, "{body}");
    assert!(body["tqsl_version"].is_null());
}

/// A stand-in for TQSL: records its arguments and the file it was given, then exits with
/// the code in `code`.
#[cfg(unix)]
fn fake_tqsl(dir: &std::path::Path, code: i32) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let script = dir.join("tqsl");
    let log = dir.join("args.txt");
    let copy = dir.join("signed.adi");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\necho \"$@\" > {log}\nfor last; do true; done\ncp \"$last\" {copy}\n\
             echo 'Final Status: Success(0)' >&2\nexit {code}\n",
            log = log.display(),
            copy = copy.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    script
}

#[cfg(unix)]
#[tokio::test]
async fn upload_signs_waiting_qsos_with_tqsl_and_marks_them_sent() {
    let (app, _, pool) = new_app().await;
    let dir = std::env::temp_dir().join(format!("shack-tqsl-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let tqsl = fake_tqsl(&dir, 0);
    let id = log_k3rh(&app).await;
    // Made as another callsign: not this certificate's to sign.
    send(
        &app,
        "POST",
        "/api/v1/qsos",
        Some(
            json!({"callsign": "VK2AA", "qso_date": "2026-12-07", "time_on": "08:00",
                    "band": "20m", "mode": "SSB", "station_callsign": "ZL1XYZ"}),
        ),
    )
    .await;
    // Before the start date.
    send(
        &app,
        "POST",
        "/api/v1/qsos",
        Some(
            json!({"callsign": "VK2BB", "qso_date": "2020-01-01", "time_on": "08:00",
                    "band": "20m", "mode": "SSB"}),
        ),
    )
    .await;
    let (status, body) = send(
        &app,
        "PUT",
        "/api/v1/lotw/settings",
        Some(
            json!({"username": "zl1osc", "password": "right", "station_location": "Home QTH",
                    "upload_callsign": "ZL1OSC", "upload_since": "2026-01-01",
                    "tqsl_path": tqsl.display().to_string()}),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (_, status) = send(&app, "GET", "/api/v1/lotw/status", None).await;
    assert_eq!(status["pending_upload"], 1);

    let (status, body) = send(&app, "POST", "/api/v1/lotw/upload", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["qsos"], 1);
    assert_eq!(body["marked_sent"], 1);
    assert_eq!(body["exit_code"], 0);
    let args = std::fs::read_to_string(dir.join("args.txt")).unwrap();
    assert!(
        args.starts_with("-x -d -u -a compliant -l Home QTH "),
        "{args}"
    );
    let signed = std::fs::read_to_string(dir.join("signed.adi")).unwrap();
    assert!(signed.contains("<CALL:4>K3RH"), "{signed}");
    assert!(signed.contains("<MODE:4>MFSK<SUBMODE:3>FT4"), "{signed}");
    assert!(signed.contains("<TIME_ON:6>074630"), "{signed}");
    assert!(!signed.contains("VK2"), "{signed}");

    let sent: (String,) = sqlx::query_as("SELECT lotw_qsl_sent FROM qsos WHERE id = ?")
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(sent.0, "Y");
    let (_, body) = send(&app, "POST", "/api/v1/lotw/upload", None).await;
    assert_eq!(body["message"], "nothing to upload");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[tokio::test]
async fn a_failed_upload_marks_nothing() {
    let (app, _, _) = new_app().await;
    let dir = std::env::temp_dir().join(format!("shack-tqsl-fail-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let tqsl = fake_tqsl(&dir, 11);
    log_k3rh(&app).await;
    send(
        &app,
        "PUT",
        "/api/v1/lotw/settings",
        Some(json!({"username": "zl1osc", "station_location": "Home",
                    "upload_since": "2026-01-01", "tqsl_path": tqsl.display().to_string()})),
    )
    .await;
    let (status, body) = send(&app, "POST", "/api/v1/lotw/upload", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["marked_sent"], 0);
    assert!(body["message"].as_str().unwrap().contains("reach LoTW"));
    let (_, status) = send(&app, "GET", "/api/v1/lotw/status", None).await;
    assert_eq!(status["pending_upload"], 1);
    assert!(status["last_error"].is_string());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_busy_lotw_is_asked_again() {
    let (app, fake, _pool) = new_app().await;
    save_login(&app).await;
    log_k3rh(&app).await;
    fake.lock().unwrap().busy = 2;

    let (status, body) = send(&app, "POST", "/api/v1/lotw/download", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["confirmed"], 1);
}

#[tokio::test]
async fn lotw_staying_busy_is_reported_plainly() {
    let (app, fake, _pool) = new_app().await;
    save_login(&app).await;
    fake.lock().unwrap().busy = 3;

    let (status, body) = send(&app, "POST", "/api/v1/lotw/download", None).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    let (_, status) = send(&app, "GET", "/api/v1/lotw/status", None).await;
    let error = status["last_error"].as_str().unwrap();
    assert!(error.contains("busy") && error.contains("503"), "{error}");
    assert_eq!(fake.lock().unwrap().queries.len(), 3);
}

async fn save_login(app: &Router) {
    send(
        app,
        "PUT",
        "/api/v1/lotw/settings",
        Some(json!({"username": "zl1osc", "password": "right"})),
    )
    .await;
}

#[tokio::test]
async fn a_broken_reply_is_reported_without_the_password() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    // A stand-in that promises more than it sends, then hangs up, as a dropped download does.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0u8; 4096];
            let _ = socket.read(&mut buf).await;
            let _ = socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100000\r\n\r\n<PROGRAMID:4>LoTW")
                .await;
        }
    });
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    let state = AppState::with_urls(
        pool,
        MachineKey::ephemeral(),
        QrzUrls::default(),
        LotwUrls {
            report: format!("http://{addr}/lotwreport.adi"),
            busy_retries: vec![],
        },
    );
    let app = shack_server::app(state);
    send(
        &app,
        "PUT",
        "/api/v1/lotw/settings",
        Some(json!({"username": "zl1osc", "password": "s3cret-pw"})),
    )
    .await;

    let (status, body) = send(&app, "POST", "/api/v1/lotw/download", None).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    let (_, status) = send(&app, "GET", "/api/v1/lotw/status", None).await;
    let error = status["last_error"].as_str().unwrap();
    assert!(error.contains("couldn't be read"), "{error}");
    assert!(!error.contains("s3cret-pw"), "{error}");
    assert!(!body.to_string().contains("s3cret-pw"), "{body}");
}
