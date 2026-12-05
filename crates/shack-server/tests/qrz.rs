//! QRZ.com lookups and logbook upload, against a stand-in for QRZ's two services.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::{
    Router,
    body::Body,
    extract::{Form, Query, State},
    http::{Request, StatusCode},
    routing::{get, post},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use shack_server::qrz::QrzUrls;
use shack_server::secrets::MachineKey;
use shack_server::{AppState, db};
use sqlx::SqlitePool;
use tower::ServiceExt;

// ---------------------------------------------------------------------------------------------
// A stand-in for QRZ

#[derive(Default)]
struct Fake {
    /// Session keys handed out, and which are still valid.
    sessions: Vec<(String, bool)>,
    /// Lookups answered from the database (not logins).
    lookups: usize,
    logins: usize,
    /// Expire each session after this many lookups.
    expire_after: Option<usize>,
    /// What the logbook received: (action, option, ADIF).
    logbook: Vec<(String, String, String)>,
    next_logid: u64,
}

type Shared = Arc<Mutex<Fake>>;

const RECORD: &str = "<Callsign><call>AA7BQ</call><fname>FRED</fname><name>LLOYD</name>\
    <addr2>SCOTTSDALE</addr2><state>AZ</state><country>United States</country>\
    <grid>DM32af</grid><dxcc>291</dxcc><lotw>1</lotw></Callsign>";

async fn xml(State(fake): State<Shared>, Query(q): Query<HashMap<String, String>>) -> String {
    let mut f = fake.lock().unwrap();
    let wrap = |inner: &str| {
        format!(
            "<?xml version=\"1.0\" ?><QRZDatabase version=\"1.34\" xmlns=\"http://xmldata.qrz.com\">{inner}</QRZDatabase>"
        )
    };
    if let Some(user) = q.get("username") {
        f.logins += 1;
        if user == "zl2ch" && q.get("password").map(String::as_str) == Some("right") {
            let key = format!("KEY{}", f.sessions.len() + 1);
            f.sessions.push((key.clone(), true));
            return wrap(&format!(
                "<Session><Key>{key}</Key><SubExp>Wed Jan 1 12:34:03 2027</SubExp></Session>"
            ));
        }
        return wrap("<Session><Error>Username/password incorrect</Error></Session>");
    }
    let key = q.get("s").cloned().unwrap_or_default();
    let valid = f.sessions.iter().any(|(k, ok)| *k == key && *ok);
    if !valid {
        return wrap("<Session><Error>Session Timeout</Error></Session>");
    }
    f.lookups += 1;
    if f.expire_after.is_some_and(|n| f.lookups >= n) {
        for s in &mut f.sessions {
            s.1 = false;
        }
        f.expire_after = None;
    }
    let call = q.get("callsign").cloned().unwrap_or_default();
    // A DXpedition whose cards go via Japan, and a Hawaiian station: QRZ's `country` is the
    // QSL address's, `land` the callsign's.
    let other = match call.as_str() {
        "5W1SA" => Some(
            "<Callsign><call>5W1SA</call><name>SAKUMA</name><country>Japan</country>\
             <land>Samoa</land><dxcc>190</dxcc></Callsign>",
        ),
        "KH6DC" => Some(
            "<Callsign><call>KH6DC</call><state>HI</state><country>United States</country>\
             <land>Hawaii</land><dxcc>110</dxcc></Callsign>",
        ),
        _ => None,
    };
    if call == "AA7BQ" {
        wrap(&format!("{RECORD}<Session><Key>{key}</Key></Session>"))
    } else if let Some(record) = other {
        wrap(&format!("{record}<Session><Key>{key}</Key></Session>"))
    } else {
        wrap(&format!(
            "<Session><Key>{key}</Key><Error>Not found: {call}</Error></Session>"
        ))
    }
}

async fn logbook(State(fake): State<Shared>, Form(form): Form<HashMap<String, String>>) -> String {
    let mut f = fake.lock().unwrap();
    if form.get("KEY").map(String::as_str) != Some("GOOD-KEY") {
        return "RESULT=AUTH".into();
    }
    let action = form.get("ACTION").cloned().unwrap_or_default();
    let option = form.get("OPTION").cloned().unwrap_or_default();
    let adif = form.get("ADIF").cloned().unwrap_or_default();
    f.logbook
        .push((action.clone(), option.clone(), adif.clone()));
    match action.as_str() {
        "STATUS" => "RESULT=OK&COUNT=42&CALLSIGN=ZL2CH&BOOKID=1".into(),
        // Two confirmed QSOs, HTML-escaped as QRZ sends them: one in the test log, one not.
        "FETCH" if option.contains("AFTERLOGID:0") => {
            let adif = "<call:5>5W1SA<qso_date:8>20261204<time_on:4>0324<band:3>17m\
                        <mode:3>FT8<app_qrzlog_logid:3>100<app_qrzlog_status:1>C\
                        <app_qrzlog_qsldate:8>20261205<eor>\n\
                        <call:5>NOPE1<qso_date:8>20261204<time_on:4>0500<band:3>20m\
                        <mode:3>FT8<app_qrzlog_logid:3>101<app_qrzlog_status:1>C<eor>";
            let escaped = adif.replace('<', "&lt;").replace('>', "&gt;");
            format!("RESULT=OK&COUNT=2&ADIF={escaped}")
        }
        "FETCH" => "RESULT=FAIL&COUNT=0&REASON=no log entries found".into(),
        "INSERT" if adif.contains("<CALL:5>DUPE1") => {
            "RESULT=FAIL&REASON=Unable to add QSO to database: duplicate&EXTENDED=".into()
        }
        "INSERT" if adif.contains("<CALL:5>BADQS") => {
            "RESULT=FAIL&REASON=wrong station_callsign for this logbook".into()
        }
        "INSERT" => {
            f.next_logid += 1;
            let result = if option == "REPLACE" { "REPLACE" } else { "OK" };
            format!("RESULT={result}&LOGID={}&COUNT=1", f.next_logid)
        }
        _ => "RESULT=FAIL&REASON=invalid action".into(),
    }
}

/// Starts the stand-in and returns its addresses.
async fn fake_qrz() -> (Shared, QrzUrls) {
    let fake = Shared::default();
    let router = Router::new()
        .route("/xml", get(xml))
        .route("/api", post(logbook))
        .with_state(fake.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let urls = QrzUrls {
        xml: format!("http://{addr}/xml"),
        logbook: format!("http://{addr}/api"),
    };
    (fake, urls)
}

// ---------------------------------------------------------------------------------------------
// The server

async fn setup(urls: QrzUrls) -> (Router, SqlitePool) {
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    let state = AppState::with(pool.clone(), MachineKey::ephemeral(), urls);
    (shack_server::app(state), pool)
}

async fn send(app: &Router, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
    let body = if body.is_null() {
        Body::empty()
    } else {
        Body::from(body.to_string())
    };
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(uri)
                .header("content-type", "application/json")
                .body(body)
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn add_qso(app: &Router, call: &str, date: &str) -> i64 {
    let (status, body) = send(
        app,
        "POST",
        "/api/v1/qsos",
        json!({"callsign": call, "band": "20m", "mode": "SSB", "qso_date": date,
               "time_on": "10:00", "station_callsign": "ZL2CH"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body["id"].as_i64().unwrap()
}

async fn upload_status(pool: &SqlitePool, id: i64) -> Option<String> {
    sqlx::query_scalar("SELECT qrz_upload_status FROM qsos WHERE id = ?")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

// ---------------------------------------------------------------------------------------------
// Tests

#[tokio::test]
async fn secrets_are_stored_sealed_and_never_returned() {
    let (_, urls) = fake_qrz().await;
    let (app, pool) = setup(urls).await;

    let (status, body) = send(&app, "GET", "/api/v1/qrz/settings", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["has_password"], false);
    assert_eq!(body["lookups_enabled"], true);

    let (status, body) = send(
        &app,
        "PUT",
        "/api/v1/qrz/settings",
        json!({"username": "zl2ch", "password": "right", "api_key": "good-key"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        (&body["has_password"], &body["has_api_key"]),
        (&json!(true), &json!(true))
    );
    assert!(body.get("password").is_none() && body.get("api_key").is_none());

    // Not readable in the database.
    let blob: Vec<u8> =
        sqlx::query_scalar("SELECT secret FROM sync_credentials WHERE service = 'qrz'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let text = String::from_utf8_lossy(&blob);
    assert!(
        !text.contains("right") && !text.contains("GOOD-KEY"),
        "{text}"
    );

    // Left out: kept. Empty: removed.
    let (_, body) = send(
        &app,
        "PUT",
        "/api/v1/qrz/settings",
        json!({"username": "zl2ch", "api_key": ""}),
    )
    .await;
    assert_eq!(
        (&body["has_password"], &body["has_api_key"]),
        (&json!(true), &json!(false))
    );

    // Switching upload on starts it from today.
    let (_, body) = send(
        &app,
        "PUT",
        "/api/v1/qrz/settings",
        json!({"username": "zl2ch", "sync_enabled": true}),
    )
    .await;
    let today: String = sqlx::query_scalar("SELECT date('now')")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(body["upload_since"], today);

    let (status, body) = send(
        &app,
        "PUT",
        "/api/v1/qrz/settings",
        json!({"username": "two words", "upload_since": "yesterday"}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("username"));
}

#[tokio::test]
async fn callsigns_are_looked_up_and_saved() {
    let (fake, urls) = fake_qrz().await;
    let (app, _) = setup(urls).await;

    let (status, body) = send(&app, "GET", "/api/v1/lookup/AA7BQ", Value::Null).await;
    assert_eq!(status, StatusCode::CONFLICT, "not set up yet: {body}");

    send(
        &app,
        "PUT",
        "/api/v1/qrz/settings",
        json!({"username": "zl2ch", "password": "right"}),
    )
    .await;
    let (status, body) = send(&app, "GET", "/api/v1/lookup/aa7bq", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["callsign"], "AA7BQ");
    assert_eq!(body["name"], "FRED LLOYD");
    assert_eq!(body["qth"], "SCOTTSDALE");
    assert_eq!(body["grid"], "DM32af");
    assert_eq!(body["lotw"], true);
    assert_eq!(body["stale"], false);
    assert_eq!(fake.lock().unwrap().lookups, 1);

    // The saved answer is used until it is old, or a refresh is asked for.
    send(&app, "GET", "/api/v1/lookup/AA7BQ", Value::Null).await;
    assert_eq!(fake.lock().unwrap().lookups, 1);
    send(
        &app,
        "GET",
        "/api/v1/lookup/AA7BQ?refresh=true",
        Value::Null,
    )
    .await;
    assert_eq!(fake.lock().unwrap().lookups, 2);

    // An expired session is renewed once, without the caller noticing.
    fake.lock().unwrap().expire_after = Some(2);
    for s in &mut fake.lock().unwrap().sessions {
        s.1 = false;
    }
    let logins = fake.lock().unwrap().logins;
    let (status, _) = send(
        &app,
        "GET",
        "/api/v1/lookup/AA7BQ?refresh=true",
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fake.lock().unwrap().logins, logins + 1);

    let (status, body) = send(&app, "GET", "/api/v1/lookup/ZZ9ZZZ", Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    let (status, _) = send(&app, "GET", "/api/v1/lookup/no%20way", Value::Null).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_saved_answer_is_used_when_qrz_is_unreachable() {
    let (_, urls) = fake_qrz().await;
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    let key = MachineKey::ephemeral();
    let up = shack_server::app(AppState::with(pool.clone(), key.clone(), urls));
    send(
        &up,
        "PUT",
        "/api/v1/qrz/settings",
        json!({"username": "zl2ch", "password": "right"}),
    )
    .await;
    send(&up, "GET", "/api/v1/lookup/AA7BQ", Value::Null).await;

    // The same database and key, but QRZ is gone (nothing listens on port 9).
    let gone = QrzUrls {
        xml: "http://127.0.0.1:9/xml".into(),
        logbook: "http://127.0.0.1:9/api".into(),
    };
    let down = shack_server::app(AppState::with(pool, key, gone));
    let (status, body) = send(
        &down,
        "GET",
        "/api/v1/lookup/AA7BQ?refresh=true",
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["stale"], true);
    assert_eq!(body["name"], "FRED LLOYD");
    let (status, body) = send(&down, "GET", "/api/v1/lookup/G4ABC", Value::Null).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert!(
        body["error"]
            .as_str()
            .unwrap()
            .contains("couldn't be reached")
    );
}

#[tokio::test]
async fn the_settings_can_be_tried() {
    let (_, urls) = fake_qrz().await;
    let (app, _) = setup(urls).await;
    let (_, body) = send(&app, "POST", "/api/v1/qrz/test", Value::Null).await;
    assert_eq!(body["lookups"]["ok"], false);
    assert_eq!(body["logbook"]["ok"], false);

    send(
        &app,
        "PUT",
        "/api/v1/qrz/settings",
        json!({"username": "zl2ch", "password": "right", "api_key": "GOOD-KEY"}),
    )
    .await;
    let (_, body) = send(&app, "POST", "/api/v1/qrz/test", Value::Null).await;
    assert_eq!(body["lookups"]["ok"], true, "{body}");
    assert!(
        body["lookups"]["message"]
            .as_str()
            .unwrap()
            .contains("2027")
    );
    assert_eq!(body["logbook"]["ok"], true, "{body}");
    assert!(
        body["logbook"]["message"]
            .as_str()
            .unwrap()
            .contains("ZL2CH")
    );

    send(
        &app,
        "PUT",
        "/api/v1/qrz/settings",
        json!({"username": "zl2ch", "password": "wrong", "api_key": "BAD-KEY"}),
    )
    .await;
    let (_, body) = send(&app, "POST", "/api/v1/qrz/test", Value::Null).await;
    assert_eq!(body["lookups"]["ok"], false);
    assert!(
        body["lookups"]["message"]
            .as_str()
            .unwrap()
            .contains("incorrect")
    );
    assert_eq!(body["logbook"]["ok"], false);
}

#[tokio::test]
async fn qsos_are_uploaded_once_and_changes_replace_them() {
    let (fake, urls) = fake_qrz().await;
    let (app, pool) = setup(urls).await;

    let old = add_qso(&app, "G4OLD", "2026-01-01").await;
    let new = add_qso(&app, "K1NEW", "2026-11-01").await;
    let dupe = add_qso(&app, "DUPE1", "2026-11-02").await;
    let bad = add_qso(&app, "BADQS", "2026-11-03").await;

    // Nothing goes until upload is switched on.
    let (_, body) = send(&app, "POST", "/api/v1/qrz/sync", Value::Null).await;
    assert_eq!(body["uploaded"], 0);
    assert!(fake.lock().unwrap().logbook.is_empty());

    send(
        &app,
        "PUT",
        "/api/v1/qrz/settings",
        json!({"username": "zl2ch", "api_key": "GOOD-KEY", "sync_enabled": true,
               "upload_since": "2026-06-01"}),
    )
    .await;
    let (_, status) = send(&app, "GET", "/api/v1/qrz/sync", Value::Null).await;
    assert_eq!(
        status["pending"], 3,
        "the QSO before the start date isn't counted"
    );

    let (_, body) = send(&app, "POST", "/api/v1/qrz/sync", Value::Null).await;
    assert_eq!(
        (&body["uploaded"], &body["already_there"], &body["refused"]),
        (&json!(1), &json!(1), &json!(1)),
        "{body}"
    );
    assert_eq!(body["status"]["pending"], 0);
    let failed = body["status"]["failed"].as_array().unwrap();
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0]["callsign"], "BADQS");
    assert!(
        failed[0]["error"]
            .as_str()
            .unwrap()
            .contains("station_callsign")
    );
    assert_eq!(upload_status(&pool, new).await.as_deref(), Some("Y"));
    assert_eq!(upload_status(&pool, dupe).await.as_deref(), Some("Y"));
    assert_eq!(upload_status(&pool, bad).await, None);
    assert_eq!(upload_status(&pool, old).await, None);

    // What was sent: the QSO, without Shack Suite's own fields.
    {
        let f = fake.lock().unwrap();
        let (_, _, adif) = f
            .logbook
            .iter()
            .find(|(a, _, adif)| a == "INSERT" && adif.contains("K1NEW"))
            .unwrap();
        assert!(adif.contains("<QSO_DATE:8>20261101"), "{adif}");
        assert!(adif.contains("<STATION_CALLSIGN:5>ZL2CH"), "{adif}");
        assert!(!adif.contains("APP_SHACKSUITE"), "{adif}");
        assert!(!adif.contains("QRZCOM"), "{adif}");
    }

    // A second run sends nothing: uploaded ones are done, the refused one waits for a change.
    let sent = fake.lock().unwrap().logbook.len();
    send(&app, "POST", "/api/v1/qrz/sync", Value::Null).await;
    assert_eq!(fake.lock().unwrap().logbook.len(), sent);

    // Changing an uploaded QSO marks it modified, and it goes again as a replacement.
    let (status, _) = send(
        &app,
        "PATCH",
        &format!("/api/v1/qsos/{new}"),
        json!({"rst_rcvd": "57"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(upload_status(&pool, new).await.as_deref(), Some("M"));
    // Changing only a confirmation doesn't.
    send(
        &app,
        "PATCH",
        &format!("/api/v1/qsos/{dupe}"),
        json!({"qsl_rcvd": "Y"}),
    )
    .await;
    assert_eq!(upload_status(&pool, dupe).await.as_deref(), Some("Y"));

    let (_, body) = send(&app, "POST", "/api/v1/qrz/sync", Value::Null).await;
    assert_eq!(body["replaced"], 1, "{body}");
    assert_eq!(upload_status(&pool, new).await.as_deref(), Some("Y"));
    assert!(
        fake.lock()
            .unwrap()
            .logbook
            .iter()
            .any(|(a, o, adif)| a == "INSERT" && o == "REPLACE" && adif.contains("K1NEW"))
    );

    // Retry sends the refused QSO again.
    let (_, status) = send(&app, "POST", "/api/v1/qrz/sync/retry", Value::Null).await;
    assert_eq!(status["failed"].as_array().unwrap().len(), 0);
    assert_eq!(status["pending"], 1);
    let (_, body) = send(&app, "POST", "/api/v1/qrz/sync", Value::Null).await;
    assert_eq!(body["refused"], 1);
}

#[tokio::test]
async fn a_bad_api_key_stops_upload_without_blaming_the_qsos() {
    let (fake, urls) = fake_qrz().await;
    let (app, _) = setup(urls).await;
    add_qso(&app, "K1NEW", "2026-11-01").await;
    send(
        &app,
        "PUT",
        "/api/v1/qrz/settings",
        json!({"username": "zl2ch", "api_key": "BAD-KEY", "sync_enabled": true,
               "upload_since": "2026-01-01"}),
    )
    .await;
    let (_, body) = send(&app, "POST", "/api/v1/qrz/sync", Value::Null).await;
    assert_eq!(body["refused"], 0);
    assert!(
        body["status"]["last_error"]
            .as_str()
            .unwrap()
            .contains("API key"),
        "{body}"
    );
    assert_eq!(body["status"]["pending"], 1);
    assert!(body["status"]["failed"].as_array().unwrap().is_empty());
    assert!(fake.lock().unwrap().logbook.is_empty());
}

#[tokio::test]
async fn qsos_logged_by_wsjtx_are_completed_from_a_lookup() {
    use shack_server::events::ServerEvent;
    use shackcore::wsjtx::QsoLoggedEvent;

    let (fake, urls) = fake_qrz().await;
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    let state = AppState::with(pool.clone(), MachineKey::ephemeral(), urls);
    let app = shack_server::app(state.clone());
    let mut heard = state.events.subscribe();

    // WSJT-X gave a grid but no name; the operator's own spelling of the country stands.
    let (_, body) = send(
        &app,
        "POST",
        "/api/v1/qsos",
        json!({"callsign": "AA7BQ", "band": "20m", "mode": "FT8", "qso_date": "2026-12-01",
               "time_on": "10:00", "grid": "DM33", "country": "USA"}),
    )
    .await;
    let id = body["id"].as_i64().unwrap();
    let logged = |id| {
        ServerEvent::QsoLogged(QsoLoggedEvent {
            id: Some(id),
            callsign: Some("AA7BQ".into()),
            band: Some("20m".into()),
            mode: Some("FT8".into()),
            added: true,
        })
    };
    let row = |pool: SqlitePool, id: i64| async move {
        sqlx::query_as::<
            _,
            (
                Option<String>,
                Option<String>,
                Option<String>,
                Option<String>,
            ),
        >("SELECT name, qth, grid, country FROM qsos WHERE id = ?")
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap()
    };

    // Without a QRZ login nothing is looked up or changed.
    state.events.publish(logged(id));
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(fake.lock().unwrap().lookups, 0);
    assert_eq!(row(pool.clone(), id).await.0, None);

    send(
        &app,
        "PUT",
        "/api/v1/qrz/settings",
        json!({"username": "zl2ch", "password": "right"}),
    )
    .await;
    state.events.publish(logged(id));
    let updated = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            if let Ok(ServerEvent::QsoUpdated(n)) = heard.recv().await {
                return n;
            }
        }
    })
    .await
    .expect("clients are told the QSO changed");
    assert_eq!(updated, id);
    assert_eq!(
        row(pool.clone(), id).await,
        (
            Some("FRED LLOYD".into()),
            Some("SCOTTSDALE".into()),
            Some("DM33".into()),
            Some("USA".into())
        ),
        "only the empty fields are filled"
    );

    // Nothing left to fill: no second lookup.
    let lookups = fake.lock().unwrap().lookups;
    state.events.publish(logged(id));
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(fake.lock().unwrap().lookups, lookups);
}

async fn set_up_qrz(app: &Router) {
    let (status, body) = send(
        app,
        "PUT",
        "/api/v1/qrz/settings",
        json!({"username": "zl2ch", "password": "right", "api_key": "good-key",
               "lookups_enabled": true}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

/// Waits until a QRZ job says it has finished.
async fn wait_for(app: &Router, job: &str) -> Value {
    for _ in 0..200 {
        let (_, body) = send(app, "GET", "/api/v1/qrz/jobs", Value::Null).await;
        if body[job]["running"] == false {
            return body;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    panic!("{job} didn't finish");
}

async fn countries(pool: &SqlitePool) -> Vec<(String, Option<String>)> {
    sqlx::query_as("SELECT callsign, country FROM qsos ORDER BY id")
        .fetch_all(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn countries_from_qsl_addresses_are_corrected() {
    let (fake, urls) = fake_qrz().await;
    let (app, pool) = setup(urls).await;
    set_up_qrz(&app).await;
    for (call, country) in [
        ("5W1SA", "Japan"),         // the QSL address's country: corrected
        ("5W1SA", "Samoa"),         // already right
        ("KH6DC", "United States"), // corrected to Hawaii
        ("AA7BQ", "United States"), // address and callsign agree: left alone
        ("NOPE1", "Japan"),         // QRZ doesn't know it
    ] {
        let (status, body) = send(
            &app,
            "POST",
            "/api/v1/qsos",
            json!({"callsign": call, "band": "20m", "mode": "FT8", "qso_date": "2026-12-04",
                   "time_on": "10:00", "country": country}),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
    }
    let (status, body) = send(&app, "POST", "/api/v1/qrz/country-fix", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["total"], 4);
    let jobs = wait_for(&app, "country_fix").await;
    let fix = &jobs["country_fix"];
    assert_eq!(fix["done"], 4, "{fix}");
    assert_eq!(fix["changed_calls"], 2, "{fix}");
    assert_eq!(fix["changed_qsos"], 2, "{fix}");
    assert_eq!(fix["not_found"], 1, "{fix}");
    assert!(
        fix["message"].as_str().unwrap().starts_with("Finished"),
        "{fix}"
    );
    let changes: Vec<String> = fix["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            format!(
                "{} {}>{}",
                c["call"].as_str().unwrap(),
                c["from"].as_str().unwrap(),
                c["to"].as_str().unwrap()
            )
        })
        .collect();
    assert_eq!(changes, ["KH6DC United States>Hawaii", "5W1SA Japan>Samoa"]);
    let got = countries(&pool).await;
    let want = [
        ("5W1SA", "Samoa"),
        ("5W1SA", "Samoa"),
        ("KH6DC", "Hawaii"),
        ("AA7BQ", "United States"),
        ("NOPE1", "Japan"),
    ];
    for ((call, country), (wc, wcountry)) in got.iter().zip(want) {
        assert_eq!((call.as_str(), country.as_deref()), (wc, Some(wcountry)));
    }

    // Run again: the answers are saved, so QRZ isn't asked again for the ones it knew.
    let asked = fake.lock().unwrap().lookups;
    send(&app, "POST", "/api/v1/qrz/country-fix", Value::Null).await;
    let jobs = wait_for(&app, "country_fix").await;
    assert_eq!(jobs["country_fix"]["changed_qsos"], 0);
    assert_eq!(
        fake.lock().unwrap().lookups,
        asked + 1,
        "only NOPE1, which QRZ didn't know"
    );
}

#[tokio::test]
async fn the_country_fix_needs_lookups_set_up() {
    let (_, urls) = fake_qrz().await;
    let (app, pool) = setup(urls).await;
    add_qso(&app, "5W1SA", "2026-12-04").await;
    sqlx::query("UPDATE qsos SET country = 'Japan'")
        .execute(&pool)
        .await
        .unwrap();
    send(&app, "POST", "/api/v1/qrz/country-fix", Value::Null).await;
    let jobs = wait_for(&app, "country_fix").await;
    assert!(
        jobs["country_fix"]["message"]
            .as_str()
            .unwrap()
            .contains("aren't set up"),
        "{jobs}"
    );
}

#[tokio::test]
async fn confirmations_are_downloaded_without_adding_qsos() {
    let (fake, urls) = fake_qrz().await;
    let (app, pool) = setup(urls).await;
    set_up_qrz(&app).await;
    let (status, body) = send(
        &app,
        "POST",
        "/api/v1/qsos",
        json!({"callsign": "5W1SA", "band": "17m", "mode": "FT8", "qso_date": "2026-12-04",
               "time_on": "03:24"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let id = body["id"].as_i64().unwrap();

    let (status, _) = send(&app, "POST", "/api/v1/qrz/confirmations", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let jobs = wait_for(&app, "confirmations").await;
    let c = &jobs["confirmations"];
    assert_eq!(c["last_failed"], false, "{c}");
    assert_eq!(
        c["last_result"],
        "2 confirmed QSOs from QRZ: 1 newly marked confirmed, 0 already were, 1 not in this log (not added)."
    );
    assert!(c["since"].as_str().is_some());
    let (status, extra): (String, String) = sqlx::query_as(
        "SELECT json_extract(extra_fields, '$.APP_QRZLOG_STATUS'), \
         json_extract(extra_fields, '$.APP_QRZLOG_QSLDATE') FROM qsos WHERE id = ?",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((status.as_str(), extra.as_str()), ("C", "20261205"));
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM qsos")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 1, "nothing added");
    // A confirmation isn't a change worth uploading again.
    assert_eq!(upload_status(&pool, id).await, None);

    // The next download asks only for what changed since.
    send(&app, "POST", "/api/v1/qrz/confirmations", Value::Null).await;
    let jobs = wait_for(&app, "confirmations").await;
    let fetches: Vec<String> = fake
        .lock()
        .unwrap()
        .logbook
        .iter()
        .filter(|(a, _, _)| a == "FETCH")
        .map(|(_, o, _)| o.clone())
        .collect();
    assert_eq!(fetches[0], "STATUS:CONFIRMED,MAX:250,AFTERLOGID:0");
    assert!(
        fetches[1].starts_with("MODSINCE:")
            && fetches[1].ends_with(",STATUS:CONFIRMED,MAX:250,AFTERLOGID:0"),
        "{fetches:?}"
    );
    assert_eq!(jobs["confirmations"]["last_failed"], false);
}

#[tokio::test]
async fn confirmations_need_an_api_key() {
    let (_, urls) = fake_qrz().await;
    let (app, _) = setup(urls).await;
    send(&app, "POST", "/api/v1/qrz/confirmations", Value::Null).await;
    let jobs = wait_for(&app, "confirmations").await;
    assert_eq!(jobs["confirmations"]["last_failed"], true);
    assert!(
        jobs["confirmations"]["last_result"]
            .as_str()
            .unwrap()
            .contains("API key")
    );
}

#[tokio::test]
async fn stations_heard_are_looked_up_only_when_switched_on() {
    let (fake, urls) = fake_qrz().await;
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    let state = AppState::with(pool.clone(), MachineKey::ephemeral(), urls);
    let app = shack_server::app(state.clone());
    set_up_qrz(&app).await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;

    state.qrz_jobs.want("AA7BQ".into());
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    assert_eq!(fake.lock().unwrap().lookups, 0, "off by default");

    let (status, body) = send(
        &app,
        "PUT",
        "/api/v1/qrz/automation",
        json!({"auto_lookup": true, "download_confirmations": false}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    state.qrz_jobs.want("AA7BQ".into());
    state.qrz_jobs.want("aa7bq".into()); // once only
    for _ in 0..50 {
        if fake.lock().unwrap().lookups > 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(fake.lock().unwrap().lookups, 1);
    let (_, jobs) = send(&app, "GET", "/api/v1/qrz/jobs", Value::Null).await;
    assert_eq!(jobs["auto_lookup"]["done"], 1);
    assert_eq!(jobs["auto_lookup"]["last"], "AA7BQ");
    assert_eq!(jobs["automation"]["auto_lookup"], true);
    // Not asked for again soon.
    state.qrz_jobs.want("AA7BQ".into());
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(fake.lock().unwrap().lookups, 1);
}

#[tokio::test]
async fn us_stations_are_looked_up_for_states_only_when_was_is_followed() {
    let (fake, urls) = fake_qrz().await;
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    let state = AppState::with(pool.clone(), MachineKey::ephemeral(), urls);
    let app = shack_server::app(state.clone());
    set_up_qrz(&app).await;
    let (status, _) = send(
        &app,
        "PUT",
        "/api/v1/qrz/automation",
        json!({"auto_lookup": true, "download_confirmations": false}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    state
        .dxcc
        .load("United States:            05:  08:  NA:   37.53:    91.67:     5.0:  K:\n    A,K,N,W;\n")
        .await
        .unwrap()
        .unwrap();
    // The USA is worked and confirmed on 20m CW, so a new US station is needed for nothing
    // but WAS (and a new callsign).
    let (status, body) = send(
        &app,
        "POST",
        "/api/v1/qsos",
        json!({"callsign": "W1AW", "band": "20m", "mode": "CW", "qso_date": "2026-01-01",
               "time_on": "10:00", "lotw_qsl_rcvd": "Y", "state": "CT", "grid": "FN31"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let settings = |awards: Value| json!({"awards": awards, "confirm": {"lotw": true, "card": true, "eqsl": false, "qrz": false}});
    let station = shack_server::dxcc::Station {
        call: "AA7BQ",
        band: Some("20m"),
        mode: Some("CW"),
        grid: Some("DM43"),
        comment: None,
    };
    let lookups = || fake.lock().unwrap().lookups;

    // Not following WAS: no lookup.
    send(
        &app,
        "PUT",
        "/api/v1/awards/settings",
        settings(json!(["dxcc"])),
    )
    .await;
    let standing = state.dxcc.stand_all(&[station]).await.unwrap();
    assert_eq!(standing[0].tier, shackcore::awards::Tier::NewCall);
    tokio::time::sleep(std::time::Duration::from_millis(800)).await;
    assert_eq!(
        lookups(),
        0,
        "WAS isn't followed, so no lookup for the state"
    );

    // Following WAS: looked up for its state.
    send(
        &app,
        "PUT",
        "/api/v1/awards/settings",
        settings(json!(["dxcc", "was"])),
    )
    .await;
    state.dxcc.stand_all(&[station]).await.unwrap();
    for _ in 0..50 {
        if lookups() > 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert_eq!(lookups(), 1);
}
