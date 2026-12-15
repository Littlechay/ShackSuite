//! DXpeditions: the settings, calls added by hand, and reports of a followed call becoming a
//! row of live activity. The network sources stay off, so nothing is fetched.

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

const CTY: &str = "\
United States:            05:  08:  NA:   37.53:    91.67:     5.0:  K:
    K,N,W;
Falkland Islands:         13:  16:  SA:  -51.63:    58.72:     4.0:  VP8:
    VP8;
New Zealand:              32:  60:  OC:  -41.83:  -173.27:   -12.0:  ZL:
    ZL;
";

fn spot(
    dx: &str,
    spotter: &str,
    khz: f64,
    band: &str,
    mode: Option<&str>,
    comment: &str,
) -> ServerEvent {
    let spot: shackcore::spot::Spot = serde_json::from_value(json!({
        "id": 1, "source": "cluster", "spotter": spotter, "spotter_grid": null,
        "dx_call": dx, "freq_khz": khz, "band": band, "mode": mode,
        "comment": comment, "spot_time": "2099-01-01T00:00:00Z", "received_at": "2099-01-01T00:00:00Z",
        "status": "new_call", "worked": {"before": false, "on_band": false, "on_band_mode": false},
        "position": {"lat": -51.6, "lon": -58.7, "source": "dxcc"}
    }))
    .unwrap();
    ServerEvent::Spot(Box::new(spot))
}

async fn activity(app: &Router, query: &str, rows: usize) -> Value {
    let mut body = Value::Null;
    for _ in 0..60 {
        let (status, b) = send(
            app,
            "GET",
            &format!("/api/v1/dxped/activity?{query}"),
            Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{b}");
        body = b;
        if body["rows"].as_array().unwrap().len() >= rows {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(40)).await;
    }
    body
}

#[tokio::test]
async fn follows_a_call_added_by_hand() {
    let (app, state) = setup().await;
    state.dxcc.load(CTY).await.unwrap().unwrap();

    let (status, settings) = send(&app, "GET", "/api/v1/dxped/settings", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(settings["enabled"], false, "off until switched on");

    let (status, saved) = send(
        &app,
        "PUT",
        "/api/v1/dxped/settings",
        json!({"enabled": true, "ng3k": false, "clublog": false, "pskreporter": false, "rbn": false}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["enabled"], true);

    // Not a callsign, and a bad date.
    let (status, _) = send(
        &app,
        "PUT",
        "/api/v1/dxped/manual/HELLO",
        json!({"call": "HELLO", "hidden": false}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = send(
        &app,
        "PUT",
        "/api/v1/dxped/manual/VP8TAA",
        json!({"call": "VP8TAA", "start": "12/12/2026", "hidden": false}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, entry) = send(
        &app,
        "PUT",
        "/api/v1/dxped/manual/vp8taa",
        json!({"call": "vp8taa", "entity": "Falkland Is", "note": "From the club net", "hidden": false}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{entry}");
    assert_eq!(entry["call"], "VP8TAA");

    let (_, dir) = send(&app, "GET", "/api/v1/dxped/directory", Value::Null).await;
    let d = &dir.as_array().unwrap()[0];
    assert_eq!(
        (d["call"].as_str(), d["state"].as_str()),
        (Some("VP8TAA"), Some("on_now"))
    );
    assert_eq!(d["followed"], true);
    let (_, status) = send(&app, "GET", "/api/v1/dxped/status", Value::Null).await;
    assert_eq!(status["followed"], json!(["VP8TAA"]));

    // Followed but not yet heard: listed as quiet, with no rows.
    let a = activity(&app, "minutes=30", 0).await;
    assert_eq!(a["rows"].as_array().unwrap().len(), 0);
    assert_eq!(a["quiet"][0]["call"], "VP8TAA");
    assert_eq!(a["no_station"], true);

    // A skimmer and a human spot it on 20 m CW; someone else is ignored.
    state.events.publish(spot(
        "VP8TAA",
        "W3LPL-#",
        14_023.0,
        "20m",
        Some("CW"),
        "CW 17 dB 26 WPM CQ",
    ));
    state
        .events
        .publish(spot("VP8TAA/P", "K1ABC", 14_023.2, "20m", None, "up 1"));
    state
        .events
        .publish(spot("JA1XYZ", "K1ABC", 14_025.0, "20m", Some("CW"), ""));
    let a = activity(&app, "minutes=15", 1).await;
    let rows = a["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{a}");
    let r = &rows[0];
    assert_eq!(
        (r["call"].as_str(), r["band"].as_str(), r["mode"].as_str()),
        (Some("VP8TAA"), Some("20m"), Some("CW"))
    );
    assert_eq!(r["reports"], 2);
    assert_eq!(r["reported_as"], json!(["VP8TAA/P"]));
    assert_eq!(r["sources"], json!(["cluster", "rbn"]));
    assert_eq!(r["continents"][0]["continent"], "NA");
    assert_eq!(r["continents"][0]["stations"], 2);
    assert_eq!(r["best_snr"], 17);
    assert_eq!(r["comment"], "up 1");
    assert_eq!(r["heard_here"], false);
    assert!(a["quiet"].as_array().unwrap().is_empty());

    // Filters: no FT8 rows; skimmers only still finds it.
    assert!(
        activity(&app, "modes=FT8", 0).await["rows"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        activity(&app, "sources=rbn", 1).await["rows"][0]["reports"],
        1
    );

    // Hiding a call stops it being followed; removing the entry forgets it.
    let (status, _) = send(
        &app,
        "PUT",
        "/api/v1/dxped/manual/VP8TAA",
        json!({"call": "VP8TAA", "hidden": true}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, status) = send(&app, "GET", "/api/v1/dxped/status", Value::Null).await;
    assert_eq!(status["followed"], json!([]));
    let (status, _) = send(&app, "DELETE", "/api/v1/dxped/manual/VP8TAA", Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = send(&app, "DELETE", "/api/v1/dxped/manual/VP8TAA", Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn each_row_has_a_forecast_to_this_station() {
    let (app, state) = setup().await;
    state.dxcc.load(CTY).await.unwrap().unwrap();
    send(
        &app,
        "PUT",
        "/api/v1/station",
        json!({"callsign": "ZL1OSC", "grid_square": "RE78ir"}),
    )
    .await;
    send(
        &app,
        "PUT",
        "/api/v1/dxped/settings",
        json!({"enabled": true, "ng3k": false, "clublog": false, "pskreporter": false, "rbn": false}),
    )
    .await;
    send(
        &app,
        "PUT",
        "/api/v1/dxped/manual/VP8TAA",
        json!({"call": "VP8TAA", "hidden": false}),
    )
    .await;
    state.events.publish(spot(
        "VP8TAA",
        "ZL2ABC",
        7_074.0,
        "40m",
        Some("FT8"),
        "-10 dB",
    ));
    let a = activity(&app, "minutes=60", 1).await;
    assert_eq!(a["no_station"], false);
    let r = &a["rows"][0];
    assert_eq!(r["nearest"]["call"], "ZL2ABC");
    let f = &r["forecast"];
    assert_eq!(f["mode"], "ft8");
    assert_eq!(f["placed_by"], "entity");
    assert!(f["reliability"].as_u64().unwrap() <= 100);
    assert_eq!(f["next_hours"].as_array().unwrap().len(), 6);
    assert!(f["best_hour"]["time"].is_string());
    // Nelson to the Falklands is about 8,700 km, heading south-east.
    let km = f["distance_km"].as_f64().unwrap();
    assert!((8_000.0..9_500.0).contains(&km), "{km}");
    let heading = f["bearing"].as_f64().unwrap();
    assert!((100.0..170.0).contains(&heading), "{heading}");
}
