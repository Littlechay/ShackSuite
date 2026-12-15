//! The station's equipment: saved, checked, chosen in use, and used by forecasts.

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use shack_server::{AppState, db};
use tower::ServiceExt;

async fn app() -> Router {
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    shack_server::app(AppState::new(pool))
}

async fn call(app: &Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let mut req = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(b) => {
            req = req.header("content-type", "application/json");
            Body::from(b.to_string())
        }
        None => Body::empty(),
    };
    let response = app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, value)
}

fn kit() -> Value {
    json!({
        "radios": [{"id": "r1", "name": "IC-7300", "power_w": 100}],
        "antennas": [
            {"id": "a1", "name": "3-el Yagi", "bands": ["20m", "15m"],
             "antenna": {"model": {"type": "yagi", "elements": 3, "height_m": 15}, "rotatable": true}},
            {"id": "a2", "name": "Vertical", "bands": [],
             "antenna": {"model": {"type": "vertical"}, "ground": "sea_water"}}
        ],
        "far_end": {"power_w": 100, "antenna": {"model": {"type": "dipole", "height_m": 10}}}
    })
}

#[tokio::test]
async fn equipment_is_saved_checked_and_chosen() {
    let app = app().await;
    let (status, empty) = call(&app, "GET", "/api/v1/equipment", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(empty["radios"], json!([]));
    assert_eq!(empty["two_way"], json!(true));

    let (status, saved) = call(&app, "PUT", "/api/v1/equipment", Some(kit())).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["antennas"][0]["antenna"]["ground"], "average");

    let (status, e) = call(
        &app,
        "PUT",
        "/api/v1/equipment/in-use",
        Some(json!({"radio": "r1", "power_w": 5, "antennas": {"20m": "a2"}})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{e}");
    // Another band set later keeps 20 m's choice.
    let (_, e) = call(
        &app,
        "PUT",
        "/api/v1/equipment/in-use",
        Some(json!({"radio": "r1", "power_w": 5, "antennas": {"15m": "a1"}})),
    )
    .await;
    assert_eq!(e["in_use"]["antennas"], json!({"15m": "a1", "20m": "a2"}));

    // A Yagi on 40 m, which it isn't listed for; a nonsense height.
    let (status, _) = call(
        &app,
        "PUT",
        "/api/v1/equipment/in-use",
        Some(json!({"antennas": {"40m": "a1"}})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let mut bad = kit();
    bad["antennas"][0]["antenna"]["model"]["height_m"] = json!(-3);
    let (status, body) = call(&app, "PUT", "/api/v1/equipment", Some(bad)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body.to_string().contains("height"), "{body}");
}

#[tokio::test]
async fn forecasts_use_the_power_in_use() {
    let app = app().await;
    let path = "/api/v1/forecast/path?lat=-33.87&lon=151.21&from_lat=-41.27&from_lon=173.28&mode=ssb&date=2026-12-07";
    let snr_out = |f: &Value| f["hours"][0]["bands"][5]["snr_out"].as_f64();
    call(&app, "PUT", "/api/v1/equipment", Some(kit())).await;
    let (status, full) = call(&app, "GET", path, None).await;
    assert_eq!(status, StatusCode::OK, "{full}");
    call(
        &app,
        "PUT",
        "/api/v1/equipment/in-use",
        Some(json!({"power_w": 10})),
    )
    .await;
    let (_, qrp) = call(&app, "GET", path, None).await;
    assert_eq!(full["hours"][0]["bands"][5]["band"], "20m");
    // 10 W is 10 dB below the radio's 100 W, on the way out.
    let (a, b) = (snr_out(&full).unwrap(), snr_out(&qrp).unwrap());
    assert!((a - b - 10.0).abs() <= 1.0, "{a} {b}");
}
