//! The propagation layer's paths from the server's own sources (spots, WSJT-X), its
//! settings, and the log's "like now" points.

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use shack_server::events::ServerEvent;
use shack_server::{AppState, app, db};
use tower::ServiceExt;

async fn setup() -> (Router, AppState) {
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    let state = AppState::new(pool);
    (app(state.clone()), state)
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

/// The paths for a query, once there are `n` (events are recorded by a background task).
async fn paths(app: &Router, query: &str, n: usize) -> Vec<Value> {
    let mut list = Vec::new();
    for _ in 0..50 {
        let (status, body) = send(
            app,
            "GET",
            &format!("/api/v1/prop/paths?{query}"),
            Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        list = body.as_array().unwrap().clone();
        if list.len() >= n {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(40)).await;
    }
    list
}

const CTY: &str = "\
United States:            05:  08:  NA:   37.53:    91.67:     5.0:  K:
    K,N,W;
Japan:                    25:  45:  AS:   36.40:  -138.38:    -9.0:  JA:
    JA;
New Zealand:              32:  60:  OC:  -41.83:  -173.27:   -12.0:  ZL:
    ZL;
";

fn spot_event(spotter: &str, grid: Option<&str>, comment: &str) -> ServerEvent {
    let spot: shackcore::spot::Spot = serde_json::from_value(json!({
        "id": 1, "source": "cluster", "spotter": spotter, "spotter_grid": grid,
        "dx_call": "JA1XYZ", "freq_khz": 14025.0, "band": "20m", "mode": "CW",
        "comment": comment, "spot_time": "2099-01-01T00:00:00Z", "received_at": "2099-01-01T00:00:00Z",
        "status": "new_call", "worked": {"before": false, "on_band": false, "on_band_mode": false},
        "position": {"lat": 35.6, "lon": 139.7, "source": "dxcc"}
    }))
    .unwrap();
    ServerEvent::Spot(Box::new(spot))
}

#[tokio::test]
async fn spots_and_decodes_become_paths() {
    let (app, state) = setup().await;
    state.dxcc.load(CTY).await.unwrap().unwrap();
    send(
        &app,
        "PUT",
        "/api/v1/station",
        json!({"callsign": "ZL1OSC", "grid_square": "RE78ir"}),
    )
    .await;
    // A skimmer with no locator is placed by its country; its report is read from the comment.
    state
        .events
        .publish(spot_event("W3LPL-#", None, "CW 14 dB 25 WPM CQ"));
    let list = paths(&app, "sources=cluster", 1).await;
    assert_eq!(list.len(), 1, "{list:?}");
    let p = &list[0];
    assert_eq!(
        (p["band"].as_str(), p["source"].as_str()),
        (Some("20m"), Some("cluster"))
    );
    assert_eq!(p["tx"]["call"], "JA1XYZ");
    assert_eq!(p["rx"]["call"], "W3LPL-#");
    assert_eq!(p["snr"], 14);
    assert!(
        (p["rx"]["lat"].as_f64().unwrap() - 37.53).abs() < 0.01,
        "placed in the USA"
    );

    // WSJT-X: its dial frequency gives the band; a decode is heard here, and an exchange
    // between two others is a QSO path.
    let status: shackcore::wsjtx::WsjtxLink = serde_json::from_value(json!({
        "listener": "listening", "connected": true,
        "status": {"id": "WSJT-X", "dial_freq_hz": 7_074_000, "mode": "FT8", "dx_call": "", "report": "",
                   "tx_mode": "FT8", "tx_enabled": false, "transmitting": false, "decoding": true,
                   "rx_df": 1500, "tx_df": 1500, "de_call": "ZL1OSC", "de_grid": "RE78",
                   "dx_grid": "", "sub_mode": "", "tx_message": "", "config_name": ""}
    }))
    .unwrap();
    state
        .events
        .publish(ServerEvent::WsjtxStatus(Box::new(status)));
    let decode = |message: &str, call: &str, grid: Option<&str>, lat: f64, lon: f64| {
        let d: shackcore::wsjtx::Decode = serde_json::from_value(json!({
            "id": "WSJT-X", "new": true, "time": "00:00:00", "time_ms": 0, "snr": -9, "dt": 0.1,
            "df": 1200, "mode": "~", "message": message, "low_confidence": false, "off_air": false,
            "heard": {"call": call, "grid": grid, "position": {"lat": lat, "lon": lon, "source": "grid"}}
        }))
        .unwrap();
        ServerEvent::WsjtxDecode(Box::new(d))
    };
    state
        .events
        .publish(decode("CQ W1AW FN31", "W1AW", Some("FN31"), 41.5, -73.0));
    state
        .events
        .publish(decode("W1AW JA1XYZ R-12", "JA1XYZ", None, 35.6, 139.7));
    let list = paths(&app, "sources=wsjtx&bands=40m", 3).await;
    assert_eq!(list.len(), 3, "{list:?}");
    let qso = list.iter().find(|p| p["qso"] == true).expect("a QSO path");
    assert_eq!(qso["tx"]["call"], "W1AW");
    assert_eq!(qso["rx"]["call"], "JA1XYZ");
    assert_eq!(qso["snr"], -12);
    assert!(
        list.iter()
            .any(|p| p["rx"]["call"] == "ZL1OSC" && p["tx"]["call"] == "W1AW" && p["snr"] == -9)
    );

    // Filters: band, source, window.
    let (_, none) = send(&app, "GET", "/api/v1/prop/paths?bands=10m", Value::Null).await;
    assert_eq!(none, json!([]));
    let (_, all) = send(&app, "GET", "/api/v1/prop/paths", Value::Null).await;
    assert_eq!(all.as_array().unwrap().len(), 4);
}

#[tokio::test]
async fn settings_and_the_log_like_now() {
    let (app, _) = setup().await;
    let (status, body) = send(&app, "GET", "/api/v1/prop/settings", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"global": false, "global_bands": ["20m"]}));
    let (_, body) = send(&app, "GET", "/api/v1/prop/status", Value::Null).await;
    assert_eq!(body["state"], "off");

    for (date, time, band) in [
        ("2024-12-01", "23:30", "20m"),
        ("2025-12-20", "00:20", "20m"),
        ("2025-06-01", "23:30", "20m"),
        ("2025-12-10", "23:00", "40m"),
    ] {
        let (status, body) = send(
            &app,
            "POST",
            "/api/v1/qsos",
            json!({"callsign": "W1AW", "band": band, "mode": "FT8", "qso_date": date,
                   "time_on": time, "grid": "FN31pr"}),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
    }
    let (status, body) = send(
        &app,
        "GET",
        "/api/v1/prop/season?at=2026-12-05T23:50",
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let points = body.as_array().unwrap();
    assert_eq!(points.len(), 2, "{body}");
    assert_eq!(points[0]["band"], "20m");
    assert_eq!(points[0]["qsos"], 2);
    assert_eq!(points[0]["years"], 2);
    let (_, body) = send(
        &app,
        "GET",
        "/api/v1/prop/season?at=2026-12-05T23:50&bands=40m&minutes=30",
        Value::Null,
    )
    .await;
    assert_eq!(body.as_array().unwrap().len(), 0, "40m was 50 minutes off");
}
