//! The log workspace's API: confirmation filters, sorting, totals and batch changes.

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use shack_server::{AppState, db};
use tower::ServiceExt;

async fn new_app() -> Router {
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    shack_server::app(AppState::new(pool))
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

async fn add(app: &Router, qso: Value) -> i64 {
    let (status, body) = send(app, "POST", "/api/v1/qsos", Some(qso)).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body["id"].as_i64().unwrap()
}

/// Four QSOs: a card confirmation, a LoTW confirmation, a card waiting to go, and nothing.
async fn sample(app: &Router) -> [i64; 4] {
    let base = |call: &str, date: &str, band: &str, freq: f64, mode: &str| {
        json!({"callsign": call, "qso_date": date, "time_on": "10:00", "band": band,
               "freq": freq, "mode": mode, "country": "Japan"})
    };
    let mut a = base("JA1AAA", "2026-12-01", "20m", 14.074, "FT8");
    a["qsl_sent"] = json!("Y");
    a["qsl_rcvd"] = json!("Y");
    a["qsl_sent_via"] = json!("b");
    let mut b = base("K1ABC", "2026-12-02", "40m", 7.074, "FT8");
    b["country"] = json!("United States");
    b["lotw_qsl_sent"] = json!("Y");
    b["lotw_qsl_rcvd"] = json!("Y");
    let mut c = base("VK2XYZ", "2026-12-03", "15m", 21.020, "CW");
    c["country"] = json!("Australia");
    c["qsl_sent"] = json!("R");
    let d = base("ZL3AB", "2026-12-03", "80m", 3.530, "CW");
    [
        add(app, a).await,
        add(app, b).await,
        add(app, c).await,
        add(app, d).await,
    ]
}

fn calls(body: &Value) -> Vec<String> {
    body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q["callsign"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn qsl_routes_are_stored_and_checked() {
    let app = new_app().await;
    let [a, ..] = sample(&app).await;
    let (_, body) = send(&app, "GET", &format!("/api/v1/qsos/{a}"), None).await;
    assert_eq!(body["qsl_sent_via"], "B");
    let (status, _) = send(
        &app,
        "PATCH",
        &format!("/api/v1/qsos/{a}"),
        Some(json!({"qsl_rcvd_via": "X"})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn confirmation_conditions_filter_the_log() {
    let app = new_app().await;
    sample(&app).await;
    let (_, body) = send(&app, "GET", "/api/v1/qsos?qsl=lotw:rcvd", None).await;
    assert_eq!(calls(&body), ["K1ABC"]);
    let (_, body) = send(&app, "GET", "/api/v1/qsos?qsl=card:to_send", None).await;
    assert_eq!(calls(&body), ["VK2XYZ"]);
    let (_, body) = send(
        &app,
        "GET",
        "/api/v1/qsos?qsl=card:not_rcvd,lotw:not_rcvd",
        None,
    )
    .await;
    assert_eq!(calls(&body), ["ZL3AB", "VK2XYZ"]);
    let (status, _) = send(&app, "GET", "/api/v1/qsos?qsl=fax:rcvd", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn confirmed_can_name_its_sources() {
    let app = new_app().await;
    sample(&app).await;
    let (_, body) = send(
        &app,
        "GET",
        "/api/v1/qsos?confirmed=true&confirm_by=lotw",
        None,
    )
    .await;
    assert_eq!(calls(&body), ["K1ABC"]);
    let (_, body) = send(&app, "GET", "/api/v1/qsos?confirmed=true", None).await;
    assert_eq!(calls(&body), ["K1ABC", "JA1AAA"]);
}

#[tokio::test]
async fn the_log_can_be_sorted() {
    let app = new_app().await;
    sample(&app).await;
    let (_, body) = send(&app, "GET", "/api/v1/qsos?sort=call&dir=asc", None).await;
    assert_eq!(calls(&body), ["JA1AAA", "K1ABC", "VK2XYZ", "ZL3AB"]);
    let (_, body) = send(&app, "GET", "/api/v1/qsos?sort=band", None).await;
    assert_eq!(calls(&body), ["VK2XYZ", "JA1AAA", "K1ABC", "ZL3AB"]);
    let (_, body) = send(&app, "GET", "/api/v1/qsos?sort=date&dir=asc", None).await;
    assert_eq!(calls(&body)[0], "JA1AAA");
    let (status, _) = send(&app, "GET", "/api/v1/qsos?sort=bogus", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn the_summary_adds_up_what_the_filter_selects() {
    let app = new_app().await;
    sample(&app).await;
    let (status, body) = send(&app, "GET", "/api/v1/qsos/summary", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["qsos"], 4);
    assert_eq!(body["countries"], 3);
    assert_eq!(body["confirmed"], 2);
    assert_eq!(body["days"], 3);
    assert_eq!(body["last_date"], "2026-12-03");
    assert_eq!(body["by_day"][0], json!({"key": "2026-12-03", "count": 2}));
    let (_, body) = send(&app, "GET", "/api/v1/qsos/summary?mode=CW", None).await;
    assert_eq!(body["qsos"], 2);
    assert_eq!(body["modes"], json!([{"key": "CW", "count": 2}]));
}

#[tokio::test]
async fn a_batch_changes_confirmations_and_can_be_undone() {
    let app = new_app().await;
    let [_, _, c, d] = sample(&app).await;
    let (status, body) = send(
        &app,
        "POST",
        "/api/v1/qsos/batch",
        Some(json!({"items": [
            {"id": c, "changes": {"qsl_sent": "Y", "qsl_sent_date": "2026-12-08", "qsl_sent_via": "B"}},
            {"id": d, "changes": {"qsl_sent": "Y", "qsl_sent_date": "2026-12-08", "qsl_sent_via": "B"}},
            {"id": 999, "changes": {"qsl_sent": "Y"}}
        ]})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["updated"], 2);
    let previous = body["previous"].clone();
    assert_eq!(previous[0]["changes"]["qsl_sent"], "R");
    assert_eq!(previous[1]["changes"]["qsl_sent"], Value::Null);
    let (_, list) = send(&app, "GET", "/api/v1/qsos?qsl=card:sent", None).await;
    assert_eq!(calls(&list).len(), 3);

    let (status, _) = send(
        &app,
        "POST",
        "/api/v1/qsos/batch",
        Some(json!({"items": previous})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, list) = send(&app, "GET", "/api/v1/qsos?qsl=card:to_send", None).await;
    assert_eq!(calls(&list), ["VK2XYZ"]);
}

#[tokio::test]
async fn a_batch_is_all_or_nothing_and_only_touches_confirmations() {
    let app = new_app().await;
    let [a, b, ..] = sample(&app).await;
    let (status, body) = send(
        &app,
        "POST",
        "/api/v1/qsos/batch",
        Some(json!({"items": [{"id": a, "changes": {"callsign": "X1X"}}]})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    let (status, _) = send(
        &app,
        "POST",
        "/api/v1/qsos/batch",
        Some(json!({"items": [
            {"id": a, "changes": {"qsl_rcvd": "N"}},
            {"id": b, "changes": {"qsl_rcvd_date": "not a date"}}
        ]})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (_, body) = send(&app, "GET", &format!("/api/v1/qsos/{a}"), None).await;
    assert_eq!(body["qsl_rcvd"], "Y", "the first change was rolled back");
}

#[tokio::test]
async fn imported_qsl_routes_land_in_their_columns() {
    let app = new_app().await;
    let adif = "<EOH>\n<CALL:5>G4ABC<QSO_DATE:8>20261201<TIME_ON:4>1200<BAND:3>20m<MODE:3>SSB\
                <QSL_SENT_VIA:1>D<QSL_VIA:5>M0OXO<EOR>\n";
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/adif/import")
                .body(Body::from(adif))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let (_, list) = send(&app, "GET", "/api/v1/qsos", None).await;
    let q = &list["items"][0];
    assert_eq!(q["qsl_sent_via"], "D");
    assert_eq!(q["qsl_via"], "M0OXO");
    assert!(q["extra_fields"].is_null());
}

const CTY: &str = "\
England:                  14:  27:  EU:   52.77:     1.47:     0.0:  G:
    2E,G,M;
Japan:                    25:  45:  AS:   36.40:  -138.38:    -9.0:  JA:
    JA;
New Zealand:              32:  60:  OC:  -41.28:  -174.78:   -12.0:  ZL:
    ZL;
";

#[tokio::test]
async fn award_progress_counts_worked_and_confirmed() {
    let app = new_app().await;
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/v1/dxcc/cty")
                .header("content-type", "text/plain")
                .body(Body::from(CTY))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    sample(&app).await; // JA confirmed by card; K and VK not in this country file; ZL worked
    let (status, body) = send(&app, "GET", "/api/v1/awards/progress", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let dxcc = &body.as_array().unwrap()[0];
    assert_eq!(dxcc["award"], "dxcc");
    assert_eq!(dxcc["target"], 3);
    assert_eq!(dxcc["worked"], 2);
    assert_eq!(dxcc["confirmed"], 1);
    assert_eq!(dxcc["items"], json!([]));
    let waz = body
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["award"] == "waz")
        .unwrap();
    assert_eq!(waz["worked"], 2);

    let (status, body) = send(&app, "GET", "/api/v1/awards/progress/dxcc?band=80m", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["worked"], 1);
    let items = body["items"].as_array().unwrap();
    assert_eq!(items.len(), 3);
    let zl = items.iter().find(|i| i["key"] == "ZL").unwrap();
    assert_eq!(zl["label"], "New Zealand");
    assert_eq!(zl["bands"], json!(["80m"]));

    let (status, _) = send(&app, "GET", "/api/v1/awards/progress/bogus", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}
