//! eQSL.cc: uploads and inbox downloads against a stand-in for eQSL.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::{
    Router,
    body::Body,
    extract::{Query, State},
    http::{Request, StatusCode},
    routing::{get, post},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use shack_server::eqsl::EqslUrls;
use shack_server::lotw::LotwUrls;
use shack_server::qrz::QrzUrls;
use shack_server::secrets::MachineKey;
use shack_server::{AppState, db};
use tower::ServiceExt;

#[derive(Default)]
struct Fake {
    /// The query of each inbox request.
    inbox_queries: Vec<HashMap<String, String>>,
    /// The body of each upload.
    uploads: Vec<String>,
    /// QSOs eQSL has: (call, date).
    has: Vec<(String, String)>,
    /// The inbox has nothing.
    empty: bool,
}

type Shared = Arc<Mutex<Fake>>;

/// An eQSL from K3RH (logged here as FT4, which eQSL calls MFSK), and one from a station that
/// isn't in the log.
const INBOX: &str = "eQSL.cc DownloadInBox\n<PROGRAMID:4>eQSL<ADIF_VER:5>3.1.6<EOH>\n\
    <CALL:4>K3RH<QSO_DATE:8>20261207<TIME_ON:4>0747<BAND:3>40M<MODE:4>MFSK<SUBMODE:3>FT4\
    <RST_SENT:3>-10<QSL_SENT:1>Y<QSL_SENT_VIA:1>E<GRIDSQUARE:6>FN20ab<QSLSDATE:8>20261208<EOR>\n\
    <CALL:5>JA1AA<QSO_DATE:8>20261201<TIME_ON:4>1000<BAND:3>20M<MODE:2>CW<QSL_SENT:1>Y<EOR>\n";

fn logged_in(user: Option<&String>, password: Option<&String>) -> bool {
    user.map(String::as_str) == Some("ZL1OSC") && password.map(String::as_str) == Some("right")
}

async fn inbox(State(fake): State<Shared>, Query(q): Query<HashMap<String, String>>) -> String {
    let mut fake = fake.lock().unwrap();
    fake.inbox_queries.push(q.clone());
    if !logged_in(q.get("UserName"), q.get("Password")) {
        return "<html><body>Error: No such Username/Password found</body></html>".into();
    }
    if fake.empty {
        return "<html><body>Error: You have no log entries</body></html>".into();
    }
    "<HTML><BODY><H3>Your ADIF log file has been built</H3>\
     <LI><A HREF=\"../downloadedfiles/zl1osc123.adi\">.ADI file</A>\
     <LI><A HREF=\"../downloadedfiles/zl1osc123.txt\">.TXT file</A></BODY></HTML>"
        .into()
}

async fn file() -> String {
    INBOX.into()
}

/// The value of a multipart form field.
fn part<'a>(body: &'a str, name: &str) -> Option<&'a str> {
    let marker = format!("name=\"{name}\"");
    let start = body.find(&marker)? + marker.len();
    let rest = &body[start..];
    let value_start = rest.find("\r\n\r\n")? + 4;
    let value = &rest[value_start..];
    let end = value.find("\r\n--")?;
    Some(&value[..end])
}

async fn upload(State(fake): State<Shared>, body: String) -> String {
    let mut fake = fake.lock().unwrap();
    fake.uploads.push(body.clone());
    if !logged_in(
        part(&body, "EQSL_USER").map(str::to_owned).as_ref(),
        part(&body, "EQSL_PSWD").map(str::to_owned).as_ref(),
    ) {
        return "<html><body>Error: No match on eQSL_User/eQSL_Pswd</body></html>".into();
    }
    let file = part(&body, "Filename").unwrap_or_default();
    let parsed = shackcore::adif::parse(file.as_bytes()).unwrap();
    let mut lines = vec!["<!-- Reply form eQSL.cc ADIF Real-time Interface -->".to_owned()];
    let mut added = 0;
    for r in &parsed.records {
        let get = |n: &str| {
            r.iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(n))
                .map(|(_, v)| v.clone())
                .unwrap_or_default()
        };
        let (call, date) = (get("CALL"), get("QSO_DATE"));
        if call == "JA1REF" {
            lines.push(format!(
                "Warning: Y={} M=12 D=05 Bad Callsign: {call}",
                &date[..4]
            ));
        } else if fake.has.contains(&(call.clone(), date.clone())) {
            lines.push(format!(
                "Warning: Y={} M=12 D=05 Bad record: Duplicate",
                &date[..4]
            ));
        } else {
            fake.has.push((call, date));
            added += 1;
        }
    }
    lines.push(format!(
        "Result: {added} out of {} records added",
        parsed.records.len()
    ));
    format!("<html><body>{}</body></html>", lines.join("<BR>\n"))
}

async fn new_app() -> (Router, Shared, sqlx::SqlitePool) {
    let fake: Shared = Arc::default();
    let router = Router::new()
        .route("/qslcard/DownloadInBox.cfm", get(inbox))
        .route("/downloadedfiles/zl1osc123.adi", get(file))
        .route("/qslcard/ImportADIF.cfm", post(upload))
        .with_state(fake.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    let state = AppState::with_all_urls(
        pool.clone(),
        MachineKey::ephemeral(),
        QrzUrls::default(),
        LotwUrls::default(),
        EqslUrls {
            upload: format!("http://{addr}/qslcard/ImportADIF.cfm"),
            inbox: format!("http://{addr}/qslcard/DownloadInBox.cfm"),
            busy_retries: vec![],
            gap: std::time::Duration::ZERO,
        },
        shack_server::iota::IotaUrls::default(),
        shack_server::clublog::ClublogUrls::default(),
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

async fn log(app: &Router, call: &str, date: &str, time: &str, band: &str, mode: &str) -> i64 {
    let (status, body) = send(
        app,
        "POST",
        "/api/v1/qsos",
        Some(
            json!({"callsign": call, "qso_date": date, "time_on": time, "band": band,
                    "mode": mode, "station_callsign": "ZL1OSC"}),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body["id"].as_i64().unwrap()
}

async fn save(app: &Router, extra: Value) -> (StatusCode, Value) {
    let mut settings = json!({"username": "zl1osc", "password": "right"});
    for (k, v) in extra.as_object().unwrap() {
        settings[k] = v.clone();
    }
    send(app, "PUT", "/api/v1/eqsl/settings", Some(settings)).await
}

#[tokio::test]
async fn settings_keep_the_password_secret() {
    let (app, _, _) = new_app().await;
    let (status, body) = save(&app, json!({})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["username"], "ZL1OSC");
    assert_eq!(body["has_password"], true);
    assert!(body.get("password").is_none());

    let (_, body) = send(&app, "POST", "/api/v1/eqsl/test", None).await;
    assert_eq!(body["login_ok"], true, "{body}");
}

#[tokio::test]
async fn the_inbox_confirms_qsos_in_the_log() {
    let (app, fake, pool) = new_app().await;
    let id = log(&app, "K3RH", "2026-12-07", "07:46:30", "40m", "FT4").await;
    save(&app, json!({})).await;

    let (status, body) = send(&app, "POST", "/api/v1/eqsl/download", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["records"], 2);
    assert_eq!(body["confirmed"], 1);
    assert_eq!(body["not_in_log"], 1);
    assert_eq!(body["details_added"], 1);

    let (rcvd, date, sent, grid): (
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
    ) = sqlx::query_as(
        "SELECT eqsl_qsl_rcvd, eqsl_rcvd_date, eqsl_qsl_sent, grid FROM qsos WHERE id = ?",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(rcvd.as_deref(), Some("Y"));
    assert_eq!(date.as_deref(), Some("2026-12-08"));
    assert_eq!(sent, None, "receiving an eQSL doesn't mean one was sent");
    assert_eq!(grid.as_deref(), Some("FN20ab"));

    // The next download asks only for what has arrived since.
    let (_, body) = send(&app, "POST", "/api/v1/eqsl/download", None).await;
    assert_eq!(body["already"], 1);
    let queries = &fake.lock().unwrap().inbox_queries;
    assert!(!queries[0].contains_key("RcvdSince"));
    assert_eq!(queries[1]["RcvdSince"].len(), 12);
}

#[tokio::test]
async fn an_empty_inbox_is_fine() {
    let (app, fake, _) = new_app().await;
    save(&app, json!({})).await;
    fake.lock().unwrap().empty = true;
    let (status, body) = send(&app, "POST", "/api/v1/eqsl/download", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["records"], 0);
}

#[tokio::test]
async fn a_wrong_password_is_reported_plainly() {
    let (app, _, _) = new_app().await;
    send(
        &app,
        "PUT",
        "/api/v1/eqsl/settings",
        Some(json!({"username": "zl1osc", "password": "wrong"})),
    )
    .await;
    let (status, body) = send(&app, "POST", "/api/v1/eqsl/download", None).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    let (_, status) = send(&app, "GET", "/api/v1/eqsl/status", None).await;
    let error = status["last_error"].as_str().unwrap();
    assert!(error.contains("password"), "{error}");
    assert!(
        !error.contains("wrong"),
        "the password itself never appears: {error}"
    );
}

#[tokio::test]
async fn uploads_mark_qsos_sent_and_remember_refusals() {
    let (app, fake, pool) = new_app().await;
    let k3rh = log(&app, "K3RH", "2026-12-07", "07:46:30", "40m", "FT4").await;
    let ja = log(&app, "JA1AA", "2026-12-05", "10:00", "20m", "CW").await;
    let refused = log(&app, "JA1REF", "2026-12-05", "10:10", "20m", "CW").await;
    let other_call = {
        let (_, body) = send(
            &app,
            "POST",
            "/api/v1/qsos",
            Some(
                json!({"callsign": "VK2XX", "qso_date": "2026-12-05", "time_on": "11:00",
                        "band": "20m", "mode": "SSB", "station_callsign": "ZL9ZZ"}),
            ),
        )
        .await;
        body["id"].as_i64().unwrap()
    };
    // JA1AA is on eQSL already.
    fake.lock()
        .unwrap()
        .has
        .push(("JA1AA".into(), "20261205".into()));
    let (status, body) = save(&app, json!({"upload_since": "2026-12-01"})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (_, status) = send(&app, "GET", "/api/v1/eqsl/status", None).await;
    assert_eq!(
        status["pending_upload"], 3,
        "not the QSO made as another callsign"
    );

    let (status, body) = send(&app, "POST", "/api/v1/eqsl/upload", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["qsos"], 3);
    assert_eq!(body["added"], 1);
    assert_eq!(body["duplicates"], 1);
    assert_eq!(body["rejected"], 1);
    assert_eq!(body["marked_sent"], 2);

    let sent = |id: i64| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, Option<String>>("SELECT eqsl_qsl_sent FROM qsos WHERE id = ?")
                .bind(id)
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };
    assert_eq!(sent(k3rh).await.as_deref(), Some("Y"));
    assert_eq!(sent(ja).await.as_deref(), Some("Y"));
    assert_eq!(sent(refused).await, None);
    assert_eq!(sent(other_call).await, None);

    // The refused QSO isn't tried again until asked.
    let (_, status) = send(&app, "GET", "/api/v1/eqsl/status", None).await;
    assert_eq!(status["pending_upload"], 0);
    assert_eq!(status["failed"][0]["callsign"], "JA1REF");
    assert!(
        status["failed"][0]["error"]
            .as_str()
            .unwrap()
            .contains("Bad Callsign")
    );
    let (code, _) = send(&app, "POST", "/api/v1/eqsl/retry", None).await;
    assert_eq!(code, StatusCode::NO_CONTENT);
    let (_, status) = send(&app, "GET", "/api/v1/eqsl/status", None).await;
    assert_eq!(status["pending_upload"], 1);
}
