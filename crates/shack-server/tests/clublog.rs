//! Club Log: uploads and log matches against a stand-in for Club Log's REST API.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::{
    Json, Router,
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderMap, Request, StatusCode},
    routing::{get, post},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use shack_server::clublog::ClublogUrls;
use shack_server::eqsl::EqslUrls;
use shack_server::iota::IotaUrls;
use shack_server::lotw::LotwUrls;
use shack_server::qrz::QrzUrls;
use shack_server::secrets::MachineKey;
use shack_server::{AppState, db};
use tower::ServiceExt;

#[derive(Default)]
struct Fake {
    /// Each batch sent.
    batches: Vec<Value>,
    /// The User-Agent of each request.
    agents: Vec<String>,
    /// The query of each matches request.
    match_queries: Vec<HashMap<String, String>>,
    /// QSOs Club Log has: (dxcall, datetime).
    has: Vec<(String, String)>,
    test_mode: bool,
    next_id: i64,
}

type Shared = Arc<Mutex<Fake>>;

fn authorised(fake: &Shared, headers: &HeaderMap) -> bool {
    let agent = headers
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    fake.lock().unwrap().agents.push(agent);
    headers.get("authorization").and_then(|v| v.to_str().ok()) == Some("Bearer cl_right")
}

fn refused() -> (StatusCode, Json<Value>) {
    (
        StatusCode::UNAUTHORIZED,
        Json(
            json!({"error": {"code": "unauthorised", "message": "Token not recognised", "details": null}}),
        ),
    )
}

async fn usage(State(fake): State<Shared>, headers: HeaderMap) -> (StatusCode, Json<Value>) {
    if !authorised(&fake, &headers) {
        return refused();
    }
    (StatusCode::OK, Json(json!({"days": []})))
}

async fn batch(
    State(fake): State<Shared>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    if !authorised(&fake, &headers) {
        return refused();
    }
    let mut fake = fake.lock().unwrap();
    fake.batches.push(body.clone());
    let test = fake.test_mode;
    let mut results = Vec::new();
    for q in body["qsos"].as_array().unwrap() {
        let key = match q["adif"].as_str() {
            // A record with the card's status: find the call and time in it.
            Some(adif) => {
                let parsed = shackcore::adif::parse(adif.as_bytes()).unwrap();
                let get = |n: &str| {
                    parsed.records[0]
                        .iter()
                        .find(|(k, _)| k.eq_ignore_ascii_case(n))
                        .map(|(_, v)| v.clone())
                        .unwrap()
                };
                let (d, t) = (get("QSO_DATE"), get("TIME_ON"));
                (
                    get("CALL"),
                    format!(
                        "{}-{}-{}T{}:{}:{}Z",
                        &d[..4],
                        &d[4..6],
                        &d[6..8],
                        &t[..2],
                        &t[2..4],
                        &t[4..6]
                    ),
                )
            }
            None => (
                q["dxcall"].as_str().unwrap().to_owned(),
                q["datetime"].as_str().unwrap().to_owned(),
            ),
        };
        if key.0 == "JA1REF" {
            results
                .push(json!({"status": "rejected", "message": "Callsign not valid for this DXCC"}));
        } else if fake.has.contains(&key) {
            let status = if q.get("adif").is_some() {
                "updated"
            } else {
                "duplicate"
            };
            results.push(json!({"status": status, "qsoid": 1}));
        } else {
            fake.next_id += 1;
            if !test {
                fake.has.push(key);
            }
            results.push(json!({"status": "created", "qsoid": if test { Value::Null } else { json!(fake.next_id) }}));
        }
    }
    (
        StatusCode::OK,
        Json(json!({"test_mode": test, "results": results})),
    )
}

async fn matches(
    State(fake): State<Shared>,
    headers: HeaderMap,
    Path(call): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> (StatusCode, Json<Value>) {
    if !authorised(&fake, &headers) {
        return refused();
    }
    if call != "ZL1OSC" {
        return (
            StatusCode::FORBIDDEN,
            Json(
                json!({"error": {"code": "forbidden", "message": "Callsign not on this account"}}),
            ),
        );
    }
    fake.lock().unwrap().match_queries.push(q.clone());
    // Two pages: K3RH on the first, a QSO not in the log on the second.
    let page = if q.contains_key("cursor") {
        json!({"matches": [{"dxcall": "JA1AA", "dxcc": 339, "datetime": "2026-12-01T10:00:00Z", "band": 20, "mode": "CW"}]})
    } else {
        json!({"matches": [{"dxcall": "K3RH", "dxcc": 291, "qsodate": "2026-12-07T07:50:00Z", "band": "40", "mode": "FT8"}],
               "next_cursor": "page2"})
    };
    (StatusCode::OK, Json(page))
}

async fn new_app() -> (Router, Shared, sqlx::SqlitePool) {
    let fake: Shared = Arc::default();
    let router = Router::new()
        .route("/api/v1/me/usage", get(usage))
        .route("/api/v1/qso/batch", post(batch))
        .route("/api/v1/logs/{call}/matches", get(matches))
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
        EqslUrls::default(),
        IotaUrls::default(),
        ClublogUrls {
            api: format!("http://{addr}/api/v1"),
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

async fn log(app: &Router, call: &str, date: &str, time: &str, band: &str, mode: &str) -> i64 {
    let (status, body) = send(
        app,
        "POST",
        "/api/v1/qsos",
        Some(
            json!({"callsign": call, "qso_date": date, "time_on": time, "band": band,
                    "mode": mode, "station_callsign": "ZL1OSC", "rst_sent": "-10"}),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body["id"].as_i64().unwrap()
}

async fn save(app: &Router, token: &str, extra: Value) -> (StatusCode, Value) {
    let mut settings = json!({"callsign": "zl1osc", "token": token});
    for (k, v) in extra.as_object().unwrap() {
        settings[k] = v.clone();
    }
    send(app, "PUT", "/api/v1/clublog/settings", Some(settings)).await
}

#[tokio::test]
async fn the_token_is_kept_secret_and_checked() {
    let (app, fake, _) = new_app().await;
    let (status, body) = save(&app, "cl_right", json!({})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["callsign"], "ZL1OSC");
    assert_eq!(body["has_token"], true);
    assert!(body.get("token").is_none());

    let (_, body) = send(&app, "POST", "/api/v1/clublog/test", None).await;
    assert_eq!(body["ok"], true, "{body}");
    let agent = fake.lock().unwrap().agents[0].clone();
    assert!(
        agent.starts_with("ShackSuite/") && agent.ends_with("(ZL1OSC)"),
        "{agent}"
    );

    save(&app, "cl_wrong", json!({})).await;
    let (_, body) = send(&app, "POST", "/api/v1/clublog/test", None).await;
    assert_eq!(body["ok"], false);
    let message = body["message"].as_str().unwrap();
    assert!(
        message.contains("token") && message.contains("Token not recognised"),
        "{message}"
    );
    assert!(!message.contains("cl_wrong"));
}

#[tokio::test]
async fn uploads_mark_qsos_and_keep_club_logs_id() {
    let (app, fake, pool) = new_app().await;
    let k3rh = log(&app, "K3RH", "2026-12-07", "07:46:30", "40m", "FT8").await;
    let ja = log(&app, "JA1AA", "2026-12-05", "10:00", "20m", "CW").await;
    let refused = log(&app, "JA1REF", "2026-12-05", "10:10", "20m", "CW").await;
    fake.lock()
        .unwrap()
        .has
        .push(("JA1AA".into(), "2026-12-05T10:00:00Z".into()));
    let (status, body) = save(&app, "cl_right", json!({"upload_since": "2026-12-01"})).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, body) = send(&app, "POST", "/api/v1/clublog/upload", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["qsos"], 3);
    assert_eq!(body["created"], 1);
    assert_eq!(body["duplicates"], 1);
    assert_eq!(body["rejected"], 1);
    assert_eq!(body["marked_sent"], 2);

    let sent = fake.lock().unwrap().batches[0]["qsos"][0].clone();
    assert_eq!(sent["call"], "ZL1OSC");
    assert_eq!(sent["band"], "20m");
    assert_eq!(sent["datetime"], "2026-12-05T10:00:00Z");
    assert_eq!(sent["rst_sent"], "-10");

    let row = |id: i64| {
        let pool = pool.clone();
        async move {
            sqlx::query_as::<_, (Option<String>, Option<String>)>(
                "SELECT clublog_upload_status, json_extract(extra_fields, '$.APP_CLUBLOG_QSOID') \
                 FROM qsos WHERE id = ?",
            )
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap()
        }
    };
    let (status_k3rh, qsoid) = row(k3rh).await;
    assert_eq!(status_k3rh.as_deref(), Some("Y"));
    assert!(qsoid.is_some());
    assert_eq!(row(ja).await.0.as_deref(), Some("Y"));
    assert_eq!(row(refused).await.0, None);

    let (_, status) = send(&app, "GET", "/api/v1/clublog/status", None).await;
    assert_eq!(status["pending_upload"], 0);
    assert_eq!(status["failed"][0]["callsign"], "JA1REF");
    assert_eq!(status["uploaded"], 2);
}

#[tokio::test]
async fn a_test_token_marks_nothing() {
    let (app, fake, pool) = new_app().await;
    log(&app, "K3RH", "2026-12-07", "07:46:30", "40m", "FT8").await;
    fake.lock().unwrap().test_mode = true;
    save(&app, "cl_right", json!({"upload_since": "2026-12-01"})).await;
    let (_, body) = send(&app, "POST", "/api/v1/clublog/upload", None).await;
    assert_eq!(body["test_mode"], true, "{body}");
    assert_eq!(body["marked_sent"], 0);
    assert!(body["message"].as_str().unwrap().contains("test"));
    let marked: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM qsos WHERE clublog_upload_status = 'Y'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(marked, 0);
}

#[tokio::test]
async fn matches_are_paged_and_counted_when_chosen() {
    let (app, fake, pool) = new_app().await;
    let id = log(&app, "K3RH", "2026-12-07", "07:46:30", "40m", "FT8").await;
    save(&app, "cl_right", json!({})).await;
    let (status, body) = send(&app, "POST", "/api/v1/clublog/download", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["records"], 2, "both pages were read");
    assert_eq!(body["confirmed"], 1);
    assert_eq!(body["not_in_log"], 1);
    {
        let fake = fake.lock().unwrap();
        assert_eq!(fake.match_queries[1]["cursor"], "page2");
        assert!(!fake.match_queries[0].contains_key("since"));
    }
    let matched: Option<String> = sqlx::query_scalar(
        "SELECT json_extract(extra_fields, '$.APP_CLUBLOG_MATCH') FROM qsos WHERE id = ?",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(matched.as_deref(), Some("Y"));

    // The log's filter finds it, and it counts as confirmed only when Club Log is chosen.
    let (_, list) = send(&app, "GET", "/api/v1/qsos?qsl=clublog:rcvd", None).await;
    assert_eq!(list["total"], 1, "{list}");
    let (_, list) = send(&app, "GET", "/api/v1/qsos?confirmed=true", None).await;
    assert_eq!(list["total"], 0, "{list}");
    let (_, list) = send(
        &app,
        "GET",
        "/api/v1/qsos?confirmed=true&confirm_by=clublog",
        None,
    )
    .await;
    assert_eq!(list["total"], 1, "{list}");

    // The next download asks only for what's new.
    send(&app, "POST", "/api/v1/clublog/download", None).await;
    assert!(fake.lock().unwrap().match_queries[2].contains_key("since"));
}

#[tokio::test]
async fn upload_now_sends_a_whole_log_not_just_two_thousand() {
    let (app, fake, pool) = new_app().await;
    // 2,150 QSOs, a minute apart.
    let mut tx = pool.begin().await.unwrap();
    for i in 0..2150 {
        sqlx::query(
            "INSERT INTO qsos (callsign, qso_date, time_on, band, mode, station_callsign) \
             VALUES ('K3RH', date('2026-01-01', ?), time('00:00:00', ?), '20m', 'FT8', 'ZL1OSC')",
        )
        .bind(format!("+{} days", i / 1440))
        .bind(format!("+{} minutes", i % 1440))
        .execute(&mut *tx)
        .await
        .unwrap();
    }
    tx.commit().await.unwrap();
    save(&app, "cl_right", json!({"upload_since": "2026-01-01"})).await;

    let (status, body) = send(&app, "POST", "/api/v1/clublog/upload", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["qsos"], 2150);
    assert_eq!(body["marked_sent"], 2150);
    assert_eq!(fake.lock().unwrap().batches.len(), 22, "100 at a time");
    let (_, status) = send(&app, "GET", "/api/v1/clublog/status", None).await;
    assert_eq!(status["pending_upload"], 0);
}

#[tokio::test]
async fn a_card_received_after_upload_goes_to_club_log_again() {
    let (app, fake, pool) = new_app().await;
    let id = log(&app, "T31TT", "2023-06-02", "03:18", "17m", "FT8").await;
    save(&app, "cl_right", json!({"upload_since": "2023-01-01"})).await;
    let (_, body) = send(&app, "POST", "/api/v1/clublog/upload", None).await;
    assert_eq!(body["marked_sent"], 1, "{body}");

    // The card arrives.
    let (status, body) = send(
        &app,
        "POST",
        "/api/v1/qsos/batch",
        Some(json!({"items": [{"id": id, "changes": {"qsl_rcvd": "Y", "qsl_rcvd_date": "2026-12-09"}}]})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (_, status) = send(&app, "GET", "/api/v1/clublog/status", None).await;
    assert_eq!(
        status["pending_upload"], 1,
        "the change waits to go to Club Log"
    );

    let (_, body) = send(&app, "POST", "/api/v1/clublog/upload", None).await;
    assert_eq!(body["updated"], 1, "{body}");
    let sent = fake.lock().unwrap().batches[1]["qsos"][0].clone();
    let adif = sent["adif"].as_str().unwrap();
    assert!(
        adif.contains("<QSL_RCVD:1>Y") && adif.contains("<QSLRDATE:8>20261209"),
        "{adif}"
    );
    assert_eq!(sent["call"], "ZL1OSC");
    let status: Option<String> =
        sqlx::query_scalar("SELECT clublog_upload_status FROM qsos WHERE id = ?")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(status.as_deref(), Some("Y"));
}

#[tokio::test]
async fn cards_to_ask_for_are_matched_unasked_and_new() {
    let (app, _, pool) = new_app().await;
    let a = log(&app, "T31TT", "2023-06-02", "03:18", "17m", "FT8").await;
    let b = log(&app, "T31TT", "2023-06-05", "04:57", "20m", "FT8").await;
    let asked = log(&app, "T31TT", "2023-06-05", "05:44", "40m", "FT8").await;
    let confirmed_elsewhere = log(&app, "VK9XX", "2023-01-01", "01:00", "20m", "FT8").await;
    let other_vk9x = log(&app, "VK9XY", "2023-02-01", "01:00", "20m", "FT8").await;
    for (id, dxcc) in [
        (a, 31),
        (b, 31),
        (asked, 31),
        (confirmed_elsewhere, 35),
        (other_vk9x, 35),
    ] {
        sqlx::query(
            "UPDATE qsos SET dxcc = ?, extra_fields = json_set(COALESCE(extra_fields, '{}'),              '$.APP_CLUBLOG_MATCH', 'Y') WHERE id = ?",
        )
        .bind(dxcc)
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    }
    sqlx::query("UPDATE qsos SET qsl_rcvd = 'R' WHERE id = ?")
        .bind(asked)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE qsos SET lotw_qsl_rcvd = 'Y' WHERE id = ?")
        .bind(confirmed_elsewhere)
        .execute(&pool)
        .await
        .unwrap();

    let ids = |list: &Value| {
        let mut v: Vec<i64> = list["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|q| q["id"].as_i64().unwrap())
            .collect();
        v.sort();
        v
    };
    let (_, list) = send(
        &app,
        "GET",
        "/api/v1/qsos?qsl=clublog:rcvd,card:not_asked",
        None,
    )
    .await;
    assert_eq!(ids(&list), vec![a, b, confirmed_elsewhere, other_vk9x]);
    // Only where it would be a new country: VK9X is confirmed already, T31 isn't.
    let (_, list) = send(
        &app,
        "GET",
        "/api/v1/qsos?qsl=clublog:rcvd,card:not_asked&need=entity",
        None,
    )
    .await;
    assert_eq!(ids(&list), vec![a, b]);
}
