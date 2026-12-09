//! The IOTA directory and finder.

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
    routing::get,
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use shack_server::eqsl::EqslUrls;
use shack_server::iota::IotaUrls;
use shack_server::lotw::LotwUrls;
use shack_server::qrz::QrzUrls;
use shack_server::secrets::MachineKey;
use shack_server::{AppState, db};
use tower::ServiceExt;

const GROUPS: &str = r#"[
    {"refno":"NA-005","name":"Bermuda","dxcc_num":"64","latitude_max":"32.50","latitude_min":"32.17","longitude_max":"-65.00","longitude_min":"-64.50","grp_region":"","whitelist":"0","pc_credited":"75.0","comment":""},
    {"refno":"OC-134","name":"South Island","dxcc_num":"170","latitude_max":"-47.33","latitude_min":"-40.33","longitude_max":"174.50","longitude_min":"166.25","grp_region":"","whitelist":"0","pc_credited":"70.0","comment":""},
    {"refno":"OC-036","name":"North Island","dxcc_num":"170","latitude_max":"-41.67","latitude_min":"-34.35","longitude_max":"178.60","longitude_min":"172.60","grp_region":"","whitelist":"0","pc_credited":"80.7","comment":""}
]"#;
const ONE: &str = r#"[{"dxcc_num":"64","refno":"NA-005"}]"#;

async fn new_app() -> (Router, sqlx::SqlitePool) {
    // A stand-in for the IOTA website.
    let site = Router::new()
        .route("/groups.json", get(|| async { GROUPS }))
        .route("/one.json", get(|| async { ONE }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, site).await.unwrap() });
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    let state = AppState::with_all_urls(
        pool.clone(),
        MachineKey::ephemeral(),
        QrzUrls::default(),
        LotwUrls::default(),
        EqslUrls::default(),
        IotaUrls {
            groups: format!("http://{addr}/groups.json"),
            one_iota: format!("http://{addr}/one.json"),
        },
        shack_server::clublog::ClublogUrls::default(),
    );
    (shack_server::app(state), pool)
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

async fn log(app: &Router, qso: Value) -> i64 {
    let (status, body) = send(app, "POST", "/api/v1/qsos", Some(qso)).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body["id"].as_i64().unwrap()
}

#[tokio::test]
async fn the_directory_downloads_and_the_finder_suggests() {
    let (app, pool) = new_app().await;
    let (_, body) = send(&app, "GET", "/api/v1/iota/suggestions", None).await;
    assert_eq!(body, json!([]), "nothing without the directory");

    let (status, body) = send(&app, "POST", "/api/v1/iota/update", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["groups"], 3);
    assert_eq!(body["one_iota_countries"], 1);

    let bermuda = log(
        &app,
        json!({"callsign": "VP9AA", "qso_date": "2026-12-01", "time_on": "10:00", "band": "20m",
               "mode": "SSB", "dxcc": 64, "country": "Bermuda"}),
    )
    .await;
    let christchurch = log(
        &app,
        json!({"callsign": "ZL3AB", "qso_date": "2026-12-02", "time_on": "10:00", "band": "40m",
               "mode": "SSB", "dxcc": 170, "grid": "RE66hl"}),
    )
    .await;
    let with_iota = log(
        &app,
        json!({"callsign": "VP9BB", "qso_date": "2026-12-03", "time_on": "10:00", "band": "20m",
               "mode": "SSB", "dxcc": 64, "iota": "NA-005"}),
    )
    .await;
    // QRZ.com says ZL3AB is on the South Island.
    sqlx::query(
        "INSERT INTO callsign_lookups (callsign, source, data, fetched_at) \
         VALUES ('ZL3AB', 'qrz', '{\"callsign\":\"ZL3AB\",\"iota\":\"OC-134\"}', '2026-12-01')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let (_, list) = send(&app, "GET", "/api/v1/iota/suggestions", None).await;
    let list = list.as_array().unwrap();
    assert_eq!(list.len(), 2, "{list:?}");
    let find = |id: i64| list.iter().find(|s| s["qso_id"] == id).unwrap();
    assert!(!list.iter().any(|s| s["qso_id"] == with_iota));
    assert_eq!(find(bermuda)["candidates"][0]["refno"], "NA-005");
    assert_eq!(find(bermuda)["candidates"][0]["strength"], "sure");
    let zl = &find(christchurch)["candidates"][0];
    assert_eq!(zl["refno"], "OC-134");
    assert_eq!(zl["strength"], "sure", "QRZ.com and the grid agree");
    assert_eq!(zl["reasons"].as_array().unwrap().len(), 2);

    // Applying gives the QSO its reference; it drops off the list.
    let (status, body) = send(
        &app,
        "POST",
        "/api/v1/iota/apply",
        Some(json!({"items": [{"qso_id": bermuda, "refno": "na-005"}]})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["changed"], 1);
    let iota: Option<String> = sqlx::query_scalar("SELECT iota FROM qsos WHERE id = ?")
        .bind(bermuda)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(iota.as_deref(), Some("NA-005"));

    // Dismissing leaves a QSO out until asked again.
    send(
        &app,
        "POST",
        "/api/v1/iota/dismiss",
        Some(json!({"qso_ids": [christchurch]})),
    )
    .await;
    let (_, list) = send(&app, "GET", "/api/v1/iota/suggestions", None).await;
    assert_eq!(list, json!([]));
    let (_, status) = send(&app, "GET", "/api/v1/iota/status", None).await;
    assert_eq!(status["dismissed"], 1);
    send(&app, "POST", "/api/v1/iota/undismiss", None).await;
    let (_, list) = send(&app, "GET", "/api/v1/iota/suggestions", None).await;
    assert_eq!(list.as_array().unwrap().len(), 1);

    // A bad reference changes nothing.
    let (status, _) = send(
        &app,
        "POST",
        "/api/v1/iota/apply",
        Some(json!({"items": [{"qso_id": christchurch, "refno": "OC-36"}]})),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn files_downloaded_by_hand_load_too() {
    let (app, _) = new_app().await;
    let (status, body) = send(
        &app,
        "PUT",
        "/api/v1/iota/directory",
        Some(json!({"groups": GROUPS, "one_iota": ONE})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["groups"], 3);
    let (status, _) = send(
        &app,
        "PUT",
        "/api/v1/iota/directory",
        Some(json!({"groups": "<html>Not found</html>", "one_iota": ONE})),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
}
