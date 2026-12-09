//! Cluster settings, spots and the event stream, through the HTTP API.

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use shack_server::{AppState, db, spots};
use shackcore::spot::{parse_show_dx_line, parse_spot_line};
use sqlx::SqlitePool;
use tower::ServiceExt;

async fn setup() -> (Router, SqlitePool) {
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    (shack_server::app(AppState::new(pool.clone())), pool)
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

async fn add_spot(pool: &SqlitePool, line: &str) {
    let parsed = parse_spot_line(line).expect("a valid spot line");
    spots::insert_spot(pool, &parsed).await.unwrap();
}

#[tokio::test]
async fn cluster_settings_have_defaults_and_validate() {
    let (app, _) = setup().await;
    let (status, body) = send(&app, "GET", "/api/v1/cluster/settings", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["host"], "");
    assert_eq!(body["port"], 7300);
    assert_eq!(body["retention_hours"], 24);

    let good = json!({
        "host": "dxc.example.net", "port": 7373, "login_callsign": "zl1osc-2",
        "auto_connect": false, "login_commands": ["set/name Chris", ""], "retention_hours": 48
    });
    let (status, body) = send(&app, "PUT", "/api/v1/cluster/settings", good).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["login_callsign"], "ZL1OSC-2");
    assert_eq!(body["login_commands"], json!(["set/name Chris"]));

    let (_, stored) = send(&app, "GET", "/api/v1/cluster/settings", Value::Null).await;
    assert_eq!(stored["host"], "dxc.example.net");
    assert_eq!(stored["port"], 7373);
    assert_eq!(stored["login_commands"], json!(["set/name Chris"]));

    let bad = json!({"host": "no spaces!", "port": 0, "retention_hours": 500});
    let (status, body) = send(&app, "PUT", "/api/v1/cluster/settings", bad).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("host"));
}

#[tokio::test]
async fn connecting_needs_a_node_and_a_callsign() {
    let (app, _) = setup().await;
    let (status, body) = send(&app, "POST", "/api/v1/cluster/connect", Value::Null).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("cluster node"));

    send(
        &app,
        "PUT",
        "/api/v1/cluster/settings",
        json!({"host": "127.0.0.1", "port": 1, "retention_hours": 24}),
    )
    .await;
    let (status, body) = send(&app, "POST", "/api/v1/cluster/connect", Value::Null).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("callsign"));
}

#[tokio::test]
async fn commands_need_a_connection_and_a_sensible_command() {
    let (app, _) = setup().await;
    let (status, _) = send(
        &app,
        "POST",
        "/api/v1/cluster/command",
        json!({"command": "sh/dx"}),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _) = send(
        &app,
        "POST",
        "/api/v1/cluster/command",
        json!({"command": "a\nb"}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, body) = send(&app, "GET", "/api/v1/cluster/status", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["state"], "disconnected");
}

#[tokio::test]
async fn spots_are_listed_with_what_the_log_already_holds() {
    let (app, pool) = setup().await;
    // Worked G4ABC on 20m FT8.
    let qso = json!({"callsign": "g4abc", "band": "20m", "mode": "ft8",
                     "qso_date": "2026-01-31", "time_on": "12:34"});
    let (status, _) = send(&app, "POST", "/api/v1/qsos", qso).await;
    assert_eq!(status, StatusCode::CREATED);

    add_spot(&pool, "DX de K1ABC: 14074.0 G4ABC CQ FT8 1200Z").await;
    add_spot(&pool, "DX de K1ABC: 7010.0 G4ABC cw 1201Z").await;
    add_spot(&pool, "DX de K1ABC: 14030.0 G4ABC CW 1202Z").await;
    add_spot(&pool, "DX de K1ABC: 14074.0 VP8LP CQ FT8 1203Z").await;

    let (status, body) = send(&app, "GET", "/api/v1/spots", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let spots = body["spots"].as_array().unwrap();
    assert_eq!(spots.len(), 4);

    let find = |call: &str, band: &str, mode: &str| {
        spots
            .iter()
            .find(|s| s["dx_call"] == call && s["band"] == band && s["mode"] == mode)
            .unwrap_or_else(|| panic!("{call} {band} {mode}"))
    };
    let same = find("G4ABC", "20m", "FT8");
    assert_eq!(
        same["worked"],
        json!({"before": true, "on_band": true, "on_band_mode": true})
    );
    let other_band = find("G4ABC", "40m", "CW");
    assert_eq!(
        other_band["worked"],
        json!({"before": true, "on_band": false, "on_band_mode": false})
    );
    let other_mode = find("G4ABC", "20m", "CW");
    assert_eq!(
        other_mode["worked"],
        json!({"before": true, "on_band": true, "on_band_mode": false})
    );
    let new_one = find("VP8LP", "20m", "FT8");
    assert_eq!(
        new_one["worked"],
        json!({"before": false, "on_band": false, "on_band_mode": false})
    );
    assert_eq!(new_one["spotter"], "K1ABC");
    assert_eq!(new_one["source"], "cluster");
}

#[tokio::test]
async fn spots_can_be_filtered() {
    let (app, pool) = setup().await;
    add_spot(&pool, "DX de K1ABC: 14074.0 VP8LP CQ FT8").await;
    add_spot(&pool, "DX de K1ABC: 14025.0 VP8XX CW").await;
    add_spot(&pool, "DX de K1ABC: 7040.0 ZL1ABC CW").await;
    add_spot(&pool, "DX de K1ABC: 21200.0 G4XYZ").await;

    let calls = |body: &Value| -> Vec<String> {
        let mut v: Vec<String> = body["spots"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["dx_call"].as_str().unwrap().to_owned())
            .collect();
        v.sort();
        v
    };
    let get = |q: &str| {
        let app = app.clone();
        let uri = format!("/api/v1/spots{q}");
        async move { send(&app, "GET", &uri, Value::Null).await }
    };

    assert_eq!(calls(&get("?band=20m").await.1), ["VP8LP", "VP8XX"]);
    assert_eq!(
        calls(&get("?band=20M,40m").await.1),
        ["VP8LP", "VP8XX", "ZL1ABC"]
    );
    assert_eq!(calls(&get("?mode=cw").await.1), ["VP8XX", "ZL1ABC"]);
    assert_eq!(calls(&get("?call=VP8").await.1), ["VP8LP", "VP8XX"]);
    assert_eq!(calls(&get("?call=VP8L*").await.1), ["VP8LP"]);
    assert_eq!(calls(&get("?call=ZL1A?C").await.1), ["ZL1ABC"]);
    assert_eq!(calls(&get("?band=20m&mode=FT8").await.1), ["VP8LP"]);
    assert_eq!(
        get("?limit=2").await.1["spots"].as_array().unwrap().len(),
        2
    );
    // A mode the spot did not state is not guessed.
    assert_eq!(
        get("?mode=FT8").await.1["spots"].as_array().unwrap().len(),
        1
    );

    for bad in [
        "?limit=0",
        "?limit=5000",
        "?max_age_minutes=0",
        "?call=a'b",
        "?band=2%200m",
    ] {
        assert_eq!(get(bad).await.0, StatusCode::BAD_REQUEST, "{bad}");
    }
}

#[tokio::test]
async fn old_spots_can_be_excluded_and_purged() {
    let (app, pool) = setup().await;
    add_spot(&pool, "DX de K1ABC: 14074.0 VP8LP FT8").await;
    sqlx::query(
        "INSERT INTO spots (spotter, dx_call, freq_khz, band, spot_time) \
         VALUES ('K1ABC', 'ZL1OLD', 14025.0, '20m', strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-3 hours'))",
    )
    .execute(&pool)
    .await
    .unwrap();

    let (_, all) = send(&app, "GET", "/api/v1/spots", Value::Null).await;
    assert_eq!(all["spots"].as_array().unwrap().len(), 2);
    assert_eq!(all["spots"][0]["dx_call"], "VP8LP", "newest first");
    let (_, recent) = send(&app, "GET", "/api/v1/spots?max_age_minutes=60", Value::Null).await;
    assert_eq!(recent["spots"].as_array().unwrap().len(), 1);

    assert_eq!(spots::purge_spots(&pool, 2).await.unwrap(), 1);
    let (_, left) = send(&app, "GET", "/api/v1/spots", Value::Null).await;
    assert_eq!(left["spots"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_repeated_spot_is_stored_once_and_a_future_time_means_yesterday() {
    let (_, pool) = setup().await;
    let line = "DX de K1ABC: 14074.0 VP8LP FT8 1200Z";
    let parsed = parse_spot_line(line).unwrap();
    assert!(spots::insert_spot(&pool, &parsed).await.unwrap().is_some());
    assert!(spots::insert_spot(&pool, &parsed).await.unwrap().is_none());

    // A time two hours ahead of now cannot have happened yet, so it is from yesterday (or, if
    // that wraps past midnight, simply earlier today). Either way it is not in the future.
    let ahead: String = sqlx::query_scalar("SELECT strftime('%H%M', 'now', '+2 hours')")
        .fetch_one(&pool)
        .await
        .unwrap();
    let mut parsed = parse_spot_line("DX de K1ABC: 7010.0 ZL1ABC CW").unwrap();
    parsed.time_hhmm = Some(ahead);
    let spot = spots::insert_spot(&pool, &parsed).await.unwrap().unwrap();
    let in_future: i64 =
        sqlx::query_scalar("SELECT ?1 > strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '+10 minutes')")
            .bind(&spot.spot_time)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(in_future, 0, "{}", spot.spot_time);
}

#[tokio::test]
async fn the_event_stream_opens_with_the_cluster_status() {
    let (app, _) = setup().await;
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/events")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()["content-type"].to_str().unwrap(),
        "text/event-stream"
    );
    let mut body = response.into_body();
    let frame = tokio::time::timeout(std::time::Duration::from_secs(5), body.frame())
        .await
        .expect("a first event")
        .unwrap()
        .unwrap();
    let text = String::from_utf8(frame.into_data().unwrap().to_vec()).unwrap();
    assert!(text.contains("event: cluster_status"), "{text}");
    assert!(text.contains("\"state\":\"disconnected\""), "{text}");
}

const CTY: &str = "\
England:                  14:  27:  EU:   52.77:     1.47:     0.0:  G:
    2E,G,M,=G4ABC;
Falkland Islands:         13:  16:  SA:  -51.70:    59.16:     4.0:  VP8:
    VP8;
New Zealand:              32:  60:  OC:  -41.28:  -174.78:   -12.0:  ZL:
    ZL;
";

async fn put_text(app: &Router, uri: &str, text: &str) -> (StatusCode, Value) {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri(uri)
                .header("content-type", "text/plain")
                .body(Body::from(text.to_owned()))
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

fn status_of(spots: &[Value], call: &str, band: &str, mode: &str) -> Value {
    spots
        .iter()
        .find(|s| s["dx_call"] == call && s["band"] == band && s["mode"] == mode)
        .unwrap_or_else(|| panic!("{call} {band} {mode}"))["status"]
        .clone()
}

#[tokio::test]
async fn statuses_without_dxcc_data_are_judged_per_callsign() {
    let (app, pool) = setup().await;
    let qso = json!({"callsign": "g4abc", "band": "20m", "mode": "ft8",
                     "qso_date": "2026-01-31", "time_on": "12:34"});
    send(&app, "POST", "/api/v1/qsos", qso).await;
    add_spot(&pool, "DX de K1ABC: 14074.0 G4ABC CQ FT8 1200Z").await;
    add_spot(&pool, "DX de K1ABC: 7010.0 G4ABC cw 1201Z").await;
    add_spot(&pool, "DX de K1ABC: 14030.0 G4ABC CW 1202Z").await;
    add_spot(&pool, "DX de K1ABC: 14074.0 VP8LP CQ FT8 1203Z").await;

    let (_, body) = send(&app, "GET", "/api/v1/spots", Value::Null).await;
    let spots = body["spots"].as_array().unwrap();
    assert_eq!(status_of(spots, "G4ABC", "20m", "FT8"), "worked");
    assert_eq!(status_of(spots, "G4ABC", "40m", "CW"), "new_band");
    assert_eq!(status_of(spots, "G4ABC", "20m", "CW"), "new_mode");
    assert_eq!(status_of(spots, "VP8LP", "20m", "FT8"), "new_call");
    assert!(spots.iter().all(|s| s["country"].is_null()));

    let (status, body) = send(&app, "GET", "/api/v1/dxcc", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["loaded"], false);
    let (status, _) = send(&app, "GET", "/api/v1/dxcc/lookup?call=G4ABC", Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn dxcc_data_gives_atno_countries_and_confirmed_statuses() {
    let (app, pool) = setup().await;
    let (status, body) = put_text(&app, "/api/v1/dxcc/cty", "not a country file").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("cty.dat"));

    let (status, body) = put_text(&app, "/api/v1/dxcc/cty", CTY).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        (body["loaded"].clone(), body["entities"].clone()),
        (json!(true), json!(3))
    );

    // G4ABC is worked on 20m FT8 and confirmed, which makes England worked.
    let qso = json!({"callsign": "g4abc", "band": "20m", "mode": "ft8", "qsl_rcvd": "Y",
                     "qso_date": "2026-01-31", "time_on": "12:34"});
    let (status, _) = send(&app, "POST", "/api/v1/qsos", qso).await;
    assert_eq!(status, StatusCode::CREATED);

    add_spot(&pool, "DX de K1ABC: 14074.0 G4ABC CQ FT8 1200Z").await;
    add_spot(&pool, "DX de K1ABC: 14074.0 G3XYZ CQ FT8 1200Z").await;
    add_spot(&pool, "DX de K1ABC: 7010.0 G3XYZ cw 1201Z").await;
    add_spot(&pool, "DX de K1ABC: 14030.0 G3XYZ CW 1202Z").await;
    add_spot(&pool, "DX de K1ABC: 14074.0 VP8LP CQ FT8 1203Z").await;

    let (_, body) = send(&app, "GET", "/api/v1/spots", Value::Null).await;
    let spots = body["spots"].as_array().unwrap();
    assert_eq!(status_of(spots, "G4ABC", "20m", "FT8"), "confirmed");
    // Another English station: the entity is worked, this station is not.
    assert_eq!(status_of(spots, "G3XYZ", "20m", "FT8"), "new_call");
    assert_eq!(status_of(spots, "G3XYZ", "40m", "CW"), "new_band");
    assert_eq!(status_of(spots, "G3XYZ", "20m", "CW"), "new_mode");
    assert_eq!(status_of(spots, "VP8LP", "20m", "FT8"), "atno");
    let g = spots.iter().find(|s| s["dx_call"] == "G3XYZ").unwrap();
    assert_eq!(g["country"], "England");

    // Logging the new entity changes its status straight away.
    let qso = json!({"callsign": "vp8lp", "band": "20m", "mode": "ft8",
                     "qso_date": "2026-01-31", "time_on": "13:00"});
    send(&app, "POST", "/api/v1/qsos", qso).await;
    let (_, body) = send(&app, "GET", "/api/v1/spots", Value::Null).await;
    assert_eq!(
        status_of(body["spots"].as_array().unwrap(), "VP8LP", "20m", "FT8"),
        "worked"
    );

    let (status, body) = send(
        &app,
        "GET",
        "/api/v1/dxcc/lookup?call=VP8/G4ABC",
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["name"], "Falkland Islands");

    // The data survives a restart: a new state reads it back from the database.
    let app2 = shack_server::app(AppState::new(pool));
    let (_, body) = send(&app2, "GET", "/api/v1/dxcc", Value::Null).await;
    assert_eq!(body["loaded"], true);
    assert!(body["loaded_at"].is_string());
}

#[tokio::test]
async fn spots_are_placed_by_country_not_by_the_spotters_locator() {
    let (app, pool) = setup().await;
    // W3LPL's node adds the spotter's locator (FM19) to the end of the line.
    add_spot(
        &pool,
        "DX de W3LPL-#: 21025.1 VP8LP 25 dB 22 WPM CQ 1500Z FM19",
    )
    .await;
    add_spot(&pool, "DX de K1ABC: 14074.0 ZL2AB CQ FT8 1501Z").await;

    // Without DXCC data neither can be placed.
    let (_, body) = send(&app, "GET", "/api/v1/spots", Value::Null).await;
    let spots = body["spots"].as_array().unwrap();
    let find =
        |spots: &[Value], call: &str| spots.iter().find(|s| s["dx_call"] == call).unwrap().clone();
    let vp8 = find(spots, "VP8LP");
    assert_eq!(vp8["spotter_grid"], "FM19");
    assert!(vp8["position"].is_null());
    assert!(find(spots, "ZL2AB")["position"].is_null());

    // With it, both are placed in the middle of their countries.
    put_text(&app, "/api/v1/dxcc/cty", CTY).await;
    let (_, body) = send(&app, "GET", "/api/v1/spots", Value::Null).await;
    let spots = body["spots"].as_array().unwrap();
    let zl = find(spots, "ZL2AB");
    assert_eq!(zl["position"]["source"], "dxcc");
    assert_eq!(zl["position"]["lat"], -41.28);
    assert_eq!(zl["position"]["lon"], 174.78);
    let vp8 = find(spots, "VP8LP");
    assert_eq!(vp8["position"]["source"], "dxcc");
    // Nor is the spotter's square a need.
    assert!(needs_of(&vp8).iter().all(|n| !n.starts_with("grid")));
}

#[tokio::test]
async fn the_log_is_listed_as_stations_with_positions() {
    let (app, _) = setup().await;
    for qso in [
        json!({"callsign": "G4ABC", "band": "20m", "mode": "FT8", "grid": "IO91wm",
               "qso_date": "2026-01-01", "time_on": "10:00"}),
        json!({"callsign": "G4ABC", "band": "40m", "mode": "CW", "lotw_qsl_rcvd": "Y",
               "qso_date": "2026-02-01", "time_on": "10:00"}),
        json!({"callsign": "ZL2AB", "band": "20m", "mode": "SSB",
               "qso_date": "2026-03-01", "time_on": "09:00"}),
        json!({"callsign": "K1ABC", "band": "15m", "mode": "FT8", "grid": "FN42",
               "qso_date": "2025-12-25", "time_on": "23:00"}),
    ] {
        let (status, body) = send(&app, "POST", "/api/v1/qsos", qso).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
    }

    let (status, body) = send(&app, "GET", "/api/v1/log/stations", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["total"], 3);
    let stations = body["stations"].as_array().unwrap();
    // Most recently worked first.
    let calls: Vec<&str> = stations
        .iter()
        .map(|s| s["callsign"].as_str().unwrap())
        .collect();
    assert_eq!(calls, ["ZL2AB", "G4ABC", "K1ABC"]);
    let g = &stations[1];
    assert_eq!(g["qsos"], 2);
    assert_eq!(g["confirmed"], true);
    assert_eq!(g["last_date"], "2026-02-01");
    let mut bands: Vec<&str> = g["bands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b.as_str().unwrap())
        .collect();
    bands.sort_unstable();
    assert_eq!(bands, ["20m", "40m"]);
    // The locator from the latest QSO that has one, even though the latest QSO hasn't.
    assert_eq!(g["grid"], "IO91wm");
    assert_eq!(g["position"]["source"], "grid");
    assert_eq!(stations[2]["confirmed"], false);
    // No locator and no DXCC data: nowhere to put it yet.
    assert!(stations[0]["position"].is_null());

    put_text(&app, "/api/v1/dxcc/cty", CTY).await;
    let (_, body) = send(&app, "GET", "/api/v1/log/stations", Value::Null).await;
    let zl = &body["stations"][0];
    assert_eq!(zl["position"]["source"], "dxcc");
    assert_eq!(zl["country"], "New Zealand");

    // Filters apply to the QSOs counted.
    let (_, body) = send(
        &app,
        "GET",
        "/api/v1/log/stations?band=20m&mode=FT8,SSB",
        Value::Null,
    )
    .await;
    assert_eq!(body["total"], 2);
    let g = body["stations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["callsign"] == "G4ABC")
        .unwrap()
        .clone();
    assert_eq!(g["qsos"], 1);
    assert_eq!(g["confirmed"], false);
    let (_, body) = send(&app, "GET", "/api/v1/log/stations?limit=1", Value::Null).await;
    assert_eq!(
        (
            body["total"].clone(),
            body["stations"].as_array().unwrap().len()
        ),
        (json!(3), 1)
    );

    for bad in ["limit=0", "limit=20001", "band=20%20m", "mode=F%3FT8"] {
        let (status, _) = send(
            &app,
            "GET",
            &format!("/api/v1/log/stations?{bad}"),
            Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}");
    }
}

fn spot_of<'a>(spots: &'a [Value], call: &str) -> &'a Value {
    spots
        .iter()
        .find(|s| s["dx_call"] == call)
        .unwrap_or_else(|| panic!("{call}"))
}

fn needs_of(spot: &Value) -> Vec<String> {
    spot["needs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| {
            format!(
                "{}:{}:{}",
                n["award"].as_str().unwrap(),
                n["kind"].as_str().unwrap(),
                n["value"].as_str().unwrap()
            )
        })
        .collect()
}

#[tokio::test]
async fn spots_carry_award_needs_and_tiers() {
    let (app, pool) = setup().await;
    put_text(&app, "/api/v1/dxcc/cty", CTY).await;
    let (status, body) = send(&app, "GET", "/api/v1/awards/settings", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["awards"].as_array().unwrap().len(), 9);
    assert_eq!(
        body["confirm"],
        json!({"lotw": true, "card": true, "eqsl": false, "qrz": false, "clublog": false})
    );

    // England worked on 20m FT8, confirmed only by eQSL; New Zealand worked and confirmed by
    // LoTW, with the park ZL-0001.
    let qso = json!({"callsign": "g4abc", "band": "20m", "mode": "ft8", "eqsl_qsl_rcvd": "Y",
                     "grid": "IO91", "qso_date": "2026-01-31", "time_on": "12:34"});
    send(&app, "POST", "/api/v1/qsos", qso).await;
    let qso = json!({"callsign": "zl2abc", "band": "20m", "mode": "ft8", "lotw_qsl_rcvd": "Y",
                     "pota_ref": "ZL-0001", "grid": "RE78",
                     "qso_date": "2026-01-31", "time_on": "12:40"});
    send(&app, "POST", "/api/v1/qsos", qso).await;

    add_spot(&pool, "DX de K1ABC: 14074.0 VP8LP CQ FT8 1200Z").await;
    add_spot(&pool, "DX de K1ABC: 14074.0 G3XYZ FT8 1200Z").await;
    add_spot(&pool, "DX de K1ABC: 14074.0 ZL2ABC FT8 POTA ZL-0002 1201Z").await;
    add_spot(&pool, "DX de K1ABC: 14074.0 ZL2XYZ FT8 1202Z").await;

    let (_, body) = send(&app, "GET", "/api/v1/spots", Value::Null).await;
    let spots = body["spots"].as_array().unwrap();
    let vp8 = spot_of(spots, "VP8LP");
    assert_eq!(vp8["tier"], "dxcc");
    assert_eq!(needs_of(vp8)[0], "dxcc:new:Falkland Islands");
    assert!(
        needs_of(vp8).contains(&"waz:new:13".to_owned()),
        "{:?}",
        needs_of(vp8)
    );
    assert!(needs_of(vp8).contains(&"wpx:new:VP8".to_owned()));

    // eQSL doesn't count by default, so England is still unconfirmed.
    let g = spot_of(spots, "G3XYZ");
    assert_eq!(g["tier"], "dxcc_unconfirmed");
    assert!(needs_of(g).contains(&"wpx:new:G3".to_owned()));

    // A worked, confirmed station in a new park.
    let zl = spot_of(spots, "ZL2ABC");
    assert_eq!(needs_of(zl), ["pota:new:ZL-0002"]);
    assert_eq!(zl["tier"], "award");
    assert_eq!(zl["status"], "confirmed");
    // Same entity, prefix and zones: only a new callsign.
    let zl = spot_of(spots, "ZL2XYZ");
    assert!(needs_of(zl).is_empty(), "{:?}", needs_of(zl));
    assert_eq!(zl["tier"], "new_call");

    // Counting eQSL confirms England; switching awards off leaves only DXCC needs.
    let settings = json!({"awards": ["pota", "dxcc"],
                          "confirm": {"lotw": true, "card": true, "eqsl": true, "qrz": false}});
    let (status, body) = send(&app, "PUT", "/api/v1/awards/settings", settings).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["awards"], json!(["dxcc", "pota"]));
    let (_, body) = send(&app, "GET", "/api/v1/spots", Value::Null).await;
    let spots = body["spots"].as_array().unwrap();
    let g = spot_of(spots, "G3XYZ");
    assert_eq!(g["tier"], "new_call");
    assert!(needs_of(g).is_empty());
    assert_eq!(
        needs_of(spot_of(spots, "VP8LP")),
        ["dxcc:new:Falkland Islands"]
    );
}

#[tokio::test]
async fn watched_stations_are_marked() {
    let (app, pool) = setup().await;
    add_spot(&pool, "DX de K1ABC: 14074.0 VP8LP CQ FT8 1200Z").await;
    add_spot(&pool, "DX de K1ABC: 14074.0 G4ABC/MM FT8 1201Z").await;
    add_spot(&pool, "DX de K1ABC: 14074.0 ZL2AB FT8 1202Z").await;
    let list = json!([
        {"pattern": " vp8 ", "note": "Falklands"},
        {"pattern": "*/MM"},
        {"pattern": "ZL2AB", "enabled": false},
        {"pattern": "bad pattern"},
        {"pattern": "VP8", "note": "twice"}
    ]);
    let (status, body) = send(&app, "PUT", "/api/v1/watchlist", list).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body,
        json!([
            {"pattern": "VP8", "note": "Falklands", "enabled": true},
            {"pattern": "*/MM", "note": null, "enabled": true},
            {"pattern": "ZL2AB", "note": null, "enabled": false}
        ])
    );
    let (_, again) = send(&app, "GET", "/api/v1/watchlist", Value::Null).await;
    assert_eq!(again, body);
    let (_, body) = send(&app, "GET", "/api/v1/spots", Value::Null).await;
    let spots = body["spots"].as_array().unwrap();
    assert_eq!(spot_of(spots, "VP8LP")["watch"], "Falklands");
    assert_eq!(spot_of(spots, "G4ABC/MM")["watch"], "*/MM");
    assert!(spot_of(spots, "ZL2AB")["watch"].is_null());
}

const CTY_WAE: &str = "\
Italy:                    15:  28:  EU:   42.82:   -12.58:    -1.0:  I:
    I;
Sicily:                   15:  28:  EU:   37.50:   -14.00:    -1.0:  *IT9:
    IT9;
United States:            05:  08:  NA:   37.53:    91.67:     5.0:  K:
    K,N,W;
Japan:                    25:  45:  AS:   36.40:  -138.38:    -9.0:  JA:
    JA;
";

#[tokio::test]
async fn the_award_map_counts_by_band_and_mode() {
    let (app, _) = setup().await;
    put_text(&app, "/api/v1/dxcc/cty", CTY_WAE).await;
    for qso in [
        json!({"callsign": "IT9ABC", "band": "20m", "mode": "CW", "grid": "jm77lm", "lotw_qsl_rcvd": "Y",
               "iota": "eu-025", "qso_date": "2026-01-01", "time_on": "10:00"}),
        json!({"callsign": "W1AW", "band": "20m", "mode": "FT8", "grid": "FN31", "state": "ct",
               "qso_date": "2026-02-01", "time_on": "10:00"}),
        json!({"callsign": "JA1XYZ", "band": "40m", "mode": "SSB", "state": "13",
               "qso_date": "2026-03-01", "time_on": "09:00"}),
    ] {
        let (status, body) = send(&app, "POST", "/api/v1/qsos", qso).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
    }
    let (status, map) = send(&app, "GET", "/api/v1/awards/map", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{map}");
    assert_eq!(map["qsos"], 3);
    // Sicily counts for Italy.
    assert_eq!(map["entities"]["worked"], json!(["I", "JA", "K"]));
    assert_eq!(map["entities"]["confirmed"], json!(["I"]));
    assert_eq!(map["regions"]["worked"], json!(["JP-13", "US-CT"]));
    assert_eq!(map["squares"]["worked"], json!(["FN31", "JM77"]));
    assert_eq!(map["subsquares"]["worked"], json!(["JM77lm"]));
    assert_eq!(map["cq_zones"]["worked"], json!(["15", "25", "5"]));
    assert_eq!(map["islands"][0]["reference"], "EU-025");
    assert_eq!(map["islands"][0]["confirmed"], true);

    let (_, cw) = send(
        &app,
        "GET",
        "/api/v1/awards/map?band=20m&mode=cw",
        Value::Null,
    )
    .await;
    assert_eq!(cw["qsos"], 1);
    assert_eq!(cw["entities"]["worked"], json!(["I"]));
    let (_, ft8) = send(&app, "GET", "/api/v1/awards/map?mode=FT8", Value::Null).await;
    assert_eq!(ft8["entities"]["worked"], json!(["K"]));
}

#[tokio::test]
async fn a_station_is_checked_against_the_log() {
    let (app, _) = setup().await;
    put_text(&app, "/api/v1/dxcc/cty", CTY_WAE).await;
    for qso in [
        json!({"callsign": "I1ABC", "band": "20m", "mode": "CW", "lotw_qsl_rcvd": "Y",
               "qso_date": "2026-01-01", "time_on": "10:00"}),
        json!({"callsign": "IT9ABC", "band": "40m", "mode": "FT8",
               "qso_date": "2026-02-01", "time_on": "10:00"}),
        json!({"callsign": "IT9ABC", "band": "15m", "mode": "SSB",
               "qso_date": "2026-03-01", "time_on": "11:00"}),
    ] {
        send(&app, "POST", "/api/v1/qsos", qso).await;
    }
    let (status, c) = send(
        &app,
        "GET",
        "/api/v1/stations/it9abc/check?band=17m&mode=CW",
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{c}");
    assert_eq!(c["call"], "IT9ABC");
    assert_eq!(c["entity"]["name"], "Sicily");
    assert_eq!(c["entity"]["prefix"], "I");
    // Italy is worked and confirmed, but not on 17m.
    assert_eq!(c["tier"], "slot");
    let h = &c["history"];
    assert_eq!(h["entity_qsos"], 3);
    assert_eq!(h["call_qsos"], 2);
    assert_eq!(h["qsos"][0]["date"], "2026-03-01");
    let row = |band: &str| {
        h["slots"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["band"] == band)
            .unwrap()
            .clone()
    };
    assert_eq!(row("20m")["cw"], "confirmed");
    assert_eq!(row("40m")["digital"], "worked");
    assert_eq!(row("17m")["cw"], "none");

    let (status, _) = send(&app, "GET", "/api/v1/stations/%20/check", Value::Null).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn spots_are_placed_by_callbook_and_misreads_are_marked() {
    let (app, pool) = setup().await;
    put_text(&app, "/api/v1/dxcc/cty", CTY_WAE).await;
    // A saved callbook answer for W1AW, with its locator.
    let info = shackcore::qrz::CallsignInfo {
        callsign: "W1AW".into(),
        grid: Some("FN31pr".into()),
        ..Default::default()
    };
    sqlx::query(
        "INSERT INTO callsign_lookups (callsign, source, data, fetched_at) \
         VALUES ('W1AW', 'qrz', ?, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
    )
    .bind(serde_json::to_string(&info).unwrap())
    .execute(&pool)
    .await
    .unwrap();
    add_spot(&pool, "DX de K3LR: 14025.0 W1AW CW 1200Z").await;
    add_spot(&pool, "DX de K3LR: 14025.0 W1AW/MM CW 1200Z").await;
    // A skimmer's misreading, and a new country heard by one skimmer only.
    add_spot(&pool, "DX de W3LPL-#: 14025.0 K9MAN8II CW 1201Z").await;
    add_spot(&pool, "DX de W3LPL-#: 14026.0 JA1XYZ CW 1201Z").await;
    // A new country heard by two skimmers is believed.
    add_spot(&pool, "DX de W3LPL-#: 14027.0 IT9ABC CW 1201Z").await;
    add_spot(&pool, "DX de DL8LAS-#: 14027.0 IT9ABC CW 1201Z").await;

    let (status, body) = send(&app, "GET", "/api/v1/spots", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let spots = body["spots"].as_array().unwrap();
    let find = |call: &str| spots.iter().find(|s| s["dx_call"] == call).unwrap().clone();

    let w1aw = find("W1AW");
    assert_eq!(w1aw["position"]["source"], "callbook");
    assert!(w1aw["suspect"].is_null());
    // Maritime mobile: not at home, so placed by country.
    assert_eq!(find("W1AW/MM")["position"]["source"], "dxcc");

    let bust = find("K9MAN8II");
    assert_eq!(bust["suspect"], "not_a_callsign");
    let ja = find("JA1XYZ");
    assert_eq!(ja["suspect"], "one_skimmer");
    // Lowered from new country, but the need is still listed.
    assert_eq!(ja["tier"], "new_call");
    assert!(
        ja["needs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["award"] == "dxcc")
    );
    let it9 = find("IT9ABC");
    assert!(it9["suspect"].is_null());
    assert_eq!(it9["tier"], "dxcc");
}

#[tokio::test]
async fn a_spot_seen_live_and_then_listed_by_sh_dx_is_stored_once() {
    let (_, pool) = setup().await;
    let listed = parse_show_dx_line("14074.0 VP8LP  6-Dec-2026 2121Z FT8  <K1ABC>").unwrap();
    let spot = spots::insert_spot(&pool, &listed).await.unwrap().unwrap();
    assert_eq!(
        spot.spot_time, "2026-12-06T21:21:00Z",
        "the listed date is kept"
    );

    // The same spot as it was announced live (with its date filled in the same way).
    let mut live = parse_spot_line("DX de K1ABC: 14074.0 VP8LP FT8 2121Z").unwrap();
    live.date = Some("2026-12-06".into());
    assert!(spots::insert_spot(&pool, &live).await.unwrap().is_none());
}
