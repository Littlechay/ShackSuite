//! Rig control against Hamlib's real rigctld, driving its dummy radio (model 1).
//!
//! These need rigctld on the PATH (Debian and Ubuntu: `libhamlib-utils`; CI installs it). Where
//! it isn't, each test says so and passes without running.

use std::time::Duration;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use shack_server::events::ServerEvent;
use shack_server::rig::find_rigctld;
use shack_server::{AppState, db};
use shackcore::rig::RigLink;
use tokio::sync::broadcast;
use tokio::time::{sleep, timeout};
use tower::ServiceExt;

fn have_rigctld() -> bool {
    if find_rigctld("").is_some() {
        return true;
    }
    eprintln!("rigctld isn't installed: skipping (install Hamlib to run the rig tests)");
    false
}

async fn free_port() -> u16 {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    l.local_addr().unwrap().port()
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

async fn setup() -> (Router, AppState) {
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    let state = AppState::new(pool);
    (shack_server::app(state.clone()), state)
}

/// Waits for a rig state matching `want`.
async fn wait_for(
    heard: &mut broadcast::Receiver<ServerEvent>,
    what: &str,
    want: impl Fn(&shackcore::rig::RigState) -> bool,
) -> shackcore::rig::RigState {
    timeout(Duration::from_secs(15), async {
        loop {
            if let Ok(ServerEvent::RigState(s)) = heard.recv().await
                && want(&s)
            {
                return *s;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("timed out waiting for {what}"))
}

fn managed(port: u16) -> Value {
    json!({
        "enabled": true, "connection": "managed", "rigctld_path": "", "model": 1,
        "serial_port": "", "baud": 0, "extra_args": "-P RIG", "host": "127.0.0.1", "port": port,
        "poll_ms": 250, "tx_timeout_s": 10, "data_mode": "PKTUSB"
    })
}

#[tokio::test]
async fn off_by_default_and_refuses_commands() {
    let (app, _) = setup().await;
    let (_, settings) = send(&app, "GET", "/api/v1/rig/settings", Value::Null).await;
    assert_eq!(settings["enabled"], false);
    assert_eq!(settings["port"], 4532);
    let (_, state) = send(&app, "GET", "/api/v1/rig/state", Value::Null).await;
    assert_eq!(state["link"], "off");
    let (status, body) = send(&app, "POST", "/api/v1/rig/tune", json!({"freq": "14.074"})).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(body["error"].as_str().unwrap().contains("switched off"));
    let (status, _) = send(
        &app,
        "POST",
        "/api/v1/rig/tune",
        json!({"freq": "nonsense"}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let mut bad = managed(4532);
    bad["model"] = json!(1022);
    let (status, body) = send(&app, "PUT", "/api/v1/rig/settings", bad).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("serial port"));
}

#[tokio::test]
async fn says_when_rigctld_cannot_be_found() {
    let (app, state) = setup().await;
    let mut heard = state.events.subscribe();
    let mut settings = managed(free_port().await);
    settings["rigctld_path"] = json!("/nowhere/rigctld");
    send(&app, "PUT", "/api/v1/rig/settings", settings).await;
    let s = wait_for(&mut heard, "a retry", |s| s.link == RigLink::Retrying).await;
    assert!(s.message.unwrap().contains("wasn't found"));
}

#[tokio::test]
async fn reads_tunes_and_keys_a_managed_radio() {
    if !have_rigctld() {
        return;
    }
    let (app, state) = setup().await;
    let mut heard = state.events.subscribe();
    let port = free_port().await;
    let (status, _) = send(&app, "PUT", "/api/v1/rig/settings", managed(port)).await;
    assert_eq!(status, StatusCode::OK);

    // The dummy starts on 145 MHz FM.
    let s = wait_for(&mut heard, "the radio", |s| {
        s.link == RigLink::Connected && s.freq_hz.is_some()
    })
    .await;
    assert_eq!(s.freq_hz, Some(145_000_000));
    assert_eq!(s.band.as_deref(), Some("2m"));
    assert_eq!(s.rig_mode.as_deref(), Some("FM"));
    assert_eq!(s.model_name.as_deref(), Some("Hamlib Dummy"));
    assert!(!s.ptt);

    // A spot: FT8 on 20 m, with data mode PKTUSB.
    let (status, _) = send(
        &app,
        "POST",
        "/api/v1/rig/tune",
        json!({"freq": "14074", "mode": "FT8"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let s = wait_for(&mut heard, "20 m", |s| s.freq_hz == Some(14_074_000)).await;
    assert_eq!(
        (s.band.as_deref(), s.rig_mode.as_deref()),
        (Some("20m"), Some("PKTUSB"))
    );

    // SSB below 10 MHz is LSB; no mode leaves the mode alone.
    send(
        &app,
        "POST",
        "/api/v1/rig/tune",
        json!({"freq_hz": 7_150_000, "mode": "SSB"}),
    )
    .await;
    let s = wait_for(&mut heard, "40 m LSB", |s| s.freq_hz == Some(7_150_000)).await;
    assert_eq!(s.rig_mode.as_deref(), Some("LSB"));
    send(&app, "POST", "/api/v1/rig/tune", json!({"freq": "7.030"})).await;
    let s = wait_for(&mut heard, "7.030", |s| s.freq_hz == Some(7_030_000)).await;
    assert_eq!(s.rig_mode.as_deref(), Some("LSB"));
    send(&app, "POST", "/api/v1/rig/mode", json!({"rig_mode": "cw"})).await;
    wait_for(&mut heard, "CW", |s| s.rig_mode.as_deref() == Some("CW")).await;

    // PTT is a lease: unless renewed, it ends after three seconds.
    let (status, _) = send(&app, "POST", "/api/v1/rig/ptt", json!({"on": true})).await;
    assert_eq!(status, StatusCode::OK);
    let s = wait_for(&mut heard, "transmitting", |s| s.ptt).await;
    assert!(s.strength_db.is_none(), "no S-meter while transmitting");
    let s = wait_for(&mut heard, "the lease to end", |s| !s.ptt).await;
    assert!(s.message.unwrap().contains("stopped being held"));

    // Renewed, it lasts until released...
    send(&app, "POST", "/api/v1/rig/ptt", json!({"on": true})).await;
    wait_for(&mut heard, "transmitting", |s| s.ptt).await;
    for _ in 0..4 {
        sleep(Duration::from_millis(1000)).await;
        send(&app, "POST", "/api/v1/rig/ptt", json!({"on": true})).await;
    }
    assert!(state.rig.state().ptt, "still keyed while renewed");
    send(&app, "POST", "/api/v1/rig/ptt", json!({"on": false})).await;
    wait_for(&mut heard, "released", |s| !s.ptt).await;

    // ...but never longer than the time-out (10 s here), however it is renewed.
    send(&app, "POST", "/api/v1/rig/ptt", json!({"on": true})).await;
    wait_for(&mut heard, "transmitting", |s| s.ptt).await;
    let renew = {
        let app = app.clone();
        tokio::spawn(async move {
            loop {
                sleep(Duration::from_millis(1000)).await;
                send(&app, "POST", "/api/v1/rig/ptt", json!({"on": true})).await;
            }
        })
    };
    let s = wait_for(&mut heard, "the time-out", |s| !s.ptt).await;
    renew.abort();
    assert!(s.message.unwrap().contains("time-out"));

    // Off: rigctld is stopped.
    let mut off = managed(port);
    off["enabled"] = json!(false);
    send(&app, "PUT", "/api/v1/rig/settings", off).await;
    wait_for(&mut heard, "off", |s| s.link == RigLink::Off).await;
    sleep(Duration::from_millis(300)).await;
    assert!(
        tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .is_err(),
        "the managed rigctld has gone"
    );
}

#[tokio::test]
async fn shares_an_external_rigctld_and_lists_models() {
    if !have_rigctld() {
        return;
    }
    let port = free_port().await;
    let mut rigctld = tokio::process::Command::new(find_rigctld("").unwrap())
        .args(["-m", "1", "-t", &port.to_string(), "-T", "127.0.0.1"])
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    sleep(Duration::from_millis(500)).await;

    let (app, state) = setup().await;
    let mut heard = state.events.subscribe();
    let mut settings = managed(port);
    settings["connection"] = json!("external");
    send(&app, "PUT", "/api/v1/rig/settings", settings).await;
    let s = wait_for(&mut heard, "the radio", |s| {
        s.link == RigLink::Connected && s.freq_hz.is_some()
    })
    .await;
    assert_eq!(
        s.model_name, None,
        "an external rigctld's model isn't known"
    );
    assert!(s.strength_db.is_some(), "the dummy has an S-meter");

    // Another program tunes the radio through the same rigctld: the server sees it.
    let other = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .unwrap();
    let (_, mut w) = other.into_split();
    tokio::io::AsyncWriteExt::write_all(&mut w, b"F 3573000\n")
        .await
        .unwrap();
    wait_for(&mut heard, "80 m", |s| s.freq_hz == Some(3_573_000)).await;

    // rigctld goes away: the server says so and keeps trying.
    rigctld.kill().await.unwrap();
    let s = wait_for(&mut heard, "a retry", |s| s.link == RigLink::Retrying).await;
    assert!(s.message.is_some());

    let (status, models) = send(&app, "GET", "/api/v1/rig/models", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let models = models.as_array().unwrap();
    assert!(
        models
            .iter()
            .any(|m| m["number"] == 1022 && m["model"] == "FT-857")
    );
    assert!(
        models
            .iter()
            .any(|m| m["number"] == 2021 && m["maker"] == "Elecraft")
    );
}
