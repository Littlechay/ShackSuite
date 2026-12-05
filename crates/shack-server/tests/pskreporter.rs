//! PSK Reporter's live feed, against a stand-in MQTT broker that speaks just enough of
//! MQTT 3.1.1: CONNECT, SUBSCRIBE, PINGREQ and sending PUBLISH.

use std::time::Duration;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use shack_server::dxcc::Dxcc;
use shack_server::events::ServerEvent;
use shack_server::pskreporter::{PskReporter, broker_address};
use shack_server::{AppState, db};
use shackcore::pskreporter::PskLinkState;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, mpsc};
use tokio::time::timeout;
use tower::ServiceExt;

// ---------------------------------------------------------------------------------------------
// A stand-in broker

/// What the broker saw a client do.
#[derive(Debug, Clone, PartialEq)]
enum Seen {
    Connected(String),
    Subscribed(String),
    Closed,
}

struct Broker {
    port: u16,
    seen: mpsc::UnboundedReceiver<Seen>,
    /// JSON bodies to send to every subscribed client.
    publish: broadcast::Sender<String>,
}

async fn broker() -> Broker {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (seen_tx, seen) = mpsc::unbounded_channel();
    let (publish, _) = broadcast::channel::<String>(64);
    let publisher = publish.clone();
    tokio::spawn(async move {
        loop {
            let (socket, _) = listener.accept().await.unwrap();
            tokio::spawn(client(socket, seen_tx.clone(), publisher.subscribe()));
        }
    });
    Broker {
        port,
        seen,
        publish,
    }
}

async fn read_packet(socket: &mut TcpStream) -> Option<(u8, Vec<u8>)> {
    let kind = socket.read_u8().await.ok()?;
    let (mut length, mut shift) = (0usize, 0);
    loop {
        let byte = socket.read_u8().await.ok()?;
        length |= usize::from(byte & 0x7f) << shift;
        shift += 7;
        if byte & 0x80 == 0 {
            break;
        }
    }
    let mut body = vec![0; length];
    socket.read_exact(&mut body).await.ok()?;
    Some((kind, body))
}

fn string_at(body: &[u8], at: usize) -> (String, usize) {
    let n = usize::from(u16::from_be_bytes([body[at], body[at + 1]]));
    (
        String::from_utf8_lossy(&body[at + 2..at + 2 + n]).into_owned(),
        at + 2 + n,
    )
}

fn publish_packet(topic: &str, payload: &str) -> Vec<u8> {
    let mut body = (topic.len() as u16).to_be_bytes().to_vec();
    body.extend_from_slice(topic.as_bytes());
    body.extend_from_slice(payload.as_bytes());
    let mut packet = vec![0x30];
    let mut n = body.len();
    loop {
        let mut byte = (n % 128) as u8;
        n /= 128;
        if n > 0 {
            byte |= 0x80;
        }
        packet.push(byte);
        if n == 0 {
            break;
        }
    }
    packet.extend(body);
    packet
}

async fn client(
    mut socket: TcpStream,
    seen: mpsc::UnboundedSender<Seen>,
    mut publish: broadcast::Receiver<String>,
) {
    let mut topic: Option<String> = None;
    loop {
        tokio::select! {
            packet = read_packet(&mut socket) => {
                let Some((kind, body)) = packet else {
                    let _ = seen.send(Seen::Closed);
                    return;
                };
                match kind >> 4 {
                    1 => {
                        // CONNECT: protocol name, level, flags, keepalive, then the client id.
                        let (_, at) = string_at(&body, 0);
                        let (id, _) = string_at(&body, at + 4);
                        let _ = seen.send(Seen::Connected(id));
                        socket.write_all(&[0x20, 2, 0, 0]).await.unwrap();
                    }
                    8 => {
                        let (t, _) = string_at(&body, 2);
                        let _ = seen.send(Seen::Subscribed(t.clone()));
                        topic = Some(t);
                        socket.write_all(&[0x90, 3, body[0], body[1], 0]).await.unwrap();
                    }
                    12 => socket.write_all(&[0xd0, 0]).await.unwrap(),
                    14 => {
                        let _ = seen.send(Seen::Closed);
                        return;
                    }
                    _ => {}
                }
            }
            Ok(json) = publish.recv(), if topic.is_some() => {
                let t = "pskr/filter/v2/20m/FT8/ZL2CH/K1ABC/RE68/FN42/170/291";
                socket.write_all(&publish_packet(t, &json)).await.unwrap();
            }
        }
    }
}

impl Broker {
    async fn next(&mut self) -> Seen {
        timeout(Duration::from_secs(5), self.seen.recv())
            .await
            .expect("the broker hears from the server")
            .unwrap()
    }
}

// ---------------------------------------------------------------------------------------------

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

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

fn report(sq: u64, receiver: &str, grid: &str, snr: i32, age_secs: i64) -> String {
    json!({"sq": sq, "f": 14_075_600, "b": "20m", "md": "FT8", "rp": snr, "t": now() - age_secs,
           "sc": "ZL2CH", "sl": "RE68", "rc": receiver, "rl": grid, "ra": 291})
    .to_string()
}

async fn wait_for_state(heard: &mut broadcast::Receiver<ServerEvent>, want: PskLinkState) {
    timeout(Duration::from_secs(5), async {
        loop {
            if let Ok(ServerEvent::PskStatus(s)) = heard.recv().await
                && s.state == want
            {
                return;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("expected the link to become {want:?}"));
}

#[test]
fn broker_addresses_default_the_port() {
    assert_eq!(
        broker_address("mqtt.pskreporter.info"),
        ("mqtt.pskreporter.info".into(), 1883)
    );
    assert_eq!(
        broker_address("127.0.0.1:18830"),
        ("127.0.0.1".into(), 18830)
    );
}

#[tokio::test]
async fn follows_reports_of_the_station_callsign() {
    let mut broker = broker().await;
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    let mut state = AppState::new(pool.clone());
    state.pskreporter = PskReporter::start_with(
        pool.clone(),
        state.events.clone(),
        Dxcc::new(pool.clone()),
        ("127.0.0.1".into(), broker.port),
    );
    let app = shack_server::app(state.clone());
    let mut heard = state.events.subscribe();

    // Off by default: no connection.
    let (_, settings) = send(&app, "GET", "/api/v1/pskreporter/settings", Value::Null).await;
    assert_eq!(settings, json!({"enabled": false}));
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(broker.seen.try_recv().is_err());

    // On, but no station callsign yet.
    send(
        &app,
        "PUT",
        "/api/v1/pskreporter/settings",
        json!({"enabled": true}),
    )
    .await;
    wait_for_state(&mut heard, PskLinkState::NoCallsign).await;

    // A callsign: connects, identifies itself, and subscribes to that station only.
    let (status, _) = send(&app, "PUT", "/api/v1/station", json!({"callsign": "zl2ch"})).await;
    assert_eq!(status, StatusCode::OK);
    let Seen::Connected(id) = broker.next().await else {
        panic!("expected a connection")
    };
    assert!(id.starts_with("ShackSuite-ZL2CH-"), "client id {id}");
    assert_eq!(
        broker.next().await,
        Seen::Subscribed("pskr/filter/v2/+/+/ZL2CH/#".into())
    );
    wait_for_state(&mut heard, PskLinkState::Connected).await;

    // Reports arrive, are placed, and duplicates are dropped.
    broker
        .publish
        .send(report(1, "K1ABC", "FN42", -12, 600))
        .unwrap();
    broker
        .publish
        .send(report(2, "VK2XYZ", "QF56", 3, 60))
        .unwrap();
    broker
        .publish
        .send(report(2, "VK2XYZ", "QF56", 3, 60))
        .unwrap();
    let mut arrived = 0;
    timeout(Duration::from_secs(5), async {
        while arrived < 2 {
            if let Ok(ServerEvent::PskReport(_)) = heard.recv().await {
                arrived += 1;
            }
        }
    })
    .await
    .expect("two reports are announced");
    tokio::time::sleep(Duration::from_millis(100)).await;

    let (_, reports) = send(&app, "GET", "/api/v1/pskreporter/reports", Value::Null).await;
    let reports = reports.as_array().unwrap();
    assert_eq!(reports.len(), 2);
    assert_eq!(reports[0]["receiver"], "VK2XYZ", "newest first");
    assert_eq!(reports[0]["snr"], 3);
    assert_eq!(reports[0]["band"], "20m");
    assert_eq!(reports[0]["position"]["source"], "grid");
    let (_, recent) = send(
        &app,
        "GET",
        "/api/v1/pskreporter/reports?max_age_minutes=5",
        Value::Null,
    )
    .await;
    assert_eq!(
        recent.as_array().unwrap().len(),
        1,
        "the 10-minute-old report is left out"
    );
    let (_, status) = send(&app, "GET", "/api/v1/pskreporter/status", Value::Null).await;
    assert_eq!(status["state"], "connected");
    assert_eq!(status["callsign"], "ZL2CH");
    assert_eq!(status["reports"], 2);
    let newest = shackcore::pskreporter::iso_utc(now() - 120);
    assert!(
        status["last_report"].as_str().unwrap() >= newest.as_str(),
        "the newest report, not the last to arrive"
    );
    assert!(
        status["credit"]
            .as_str()
            .unwrap()
            .contains("Philip Gladstone")
    );

    // A new callsign: a new connection for it.
    send(
        &app,
        "PUT",
        "/api/v1/station",
        json!({"callsign": "ZL2CH/P"}),
    )
    .await;
    loop {
        if let Seen::Subscribed(topic) = broker.next().await {
            assert_eq!(topic, "pskr/filter/v2/+/+/ZL2CH.P/#");
            break;
        }
    }

    // Off: disconnects.
    send(
        &app,
        "PUT",
        "/api/v1/pskreporter/settings",
        json!({"enabled": false}),
    )
    .await;
    wait_for_state(&mut heard, PskLinkState::Off).await;
    loop {
        if broker.next().await == Seen::Closed {
            break;
        }
    }
}

#[tokio::test]
async fn retries_when_the_feed_cannot_be_reached() {
    // Nothing listens on this port.
    let port = TcpListener::bind("127.0.0.1:0")
        .await
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    let state = AppState::new(pool.clone());
    let psk = PskReporter::start_with(
        pool.clone(),
        state.events.clone(),
        Dxcc::new(pool.clone()),
        ("127.0.0.1".into(), port),
    );
    let mut heard = state.events.subscribe();
    sqlx::query("INSERT OR REPLACE INTO station_settings (id, callsign) VALUES (1, 'ZL2CH')")
        .execute(&pool)
        .await
        .unwrap();
    psk.apply(&shackcore::pskreporter::PskReporterSettings { enabled: true })
        .await
        .unwrap();
    wait_for_state(&mut heard, PskLinkState::Retrying).await;
    let status = psk.status();
    assert!(status.message.is_some(), "says what went wrong");
}

#[tokio::test]
async fn the_worldwide_feed_is_followed_for_chosen_bands() {
    use shack_server::events::EventBus;
    use shack_server::prop::Propagation;
    use shackcore::propagation::{PathQuery, PathSource, PropSettings};

    let mut broker = broker().await;
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    let prop = Propagation::start_with(
        pool.clone(),
        EventBus::new(),
        Dxcc::new(pool.clone()),
        ("127.0.0.1".into(), broker.port),
    );
    // Off to start with: no connection.
    assert!(
        timeout(Duration::from_millis(400), broker.seen.recv())
            .await
            .is_err(),
        "nothing connects until it is switched on"
    );
    assert_eq!(prop.feed_status().state, "off");

    let saved = prop
        .put_settings(PropSettings {
            global: true,
            global_bands: vec!["20M".into(), "11m".into(), "20m".into()],
        })
        .await
        .unwrap();
    assert_eq!(
        saved.global_bands,
        ["20m"],
        "lower case, known bands, once each"
    );
    match broker.next().await {
        Seen::Connected(id) => assert!(id.starts_with("ShackSuite-prop-"), "{id}"),
        other => panic!("expected a connection, got {other:?}"),
    }
    assert_eq!(
        broker.next().await,
        Seen::Subscribed("pskr/filter/v2/20m/#".into())
    );

    broker
        .publish
        .send(report(1, "K1ABC", "FN42", -7, 30))
        .unwrap();
    let query = PathQuery {
        bands: vec!["20m".into()],
        minutes: 30,
        sources: vec![PathSource::Pskreporter],
        limit: 100,
    };
    let paths = timeout(Duration::from_secs(5), async {
        loop {
            let p = prop.paths(&query);
            if !p.is_empty() {
                return p;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the report is recorded");
    assert_eq!(paths[0].tx.call, "ZL2CH");
    assert_eq!(paths[0].rx.call, "K1ABC");
    assert_eq!(paths[0].snr, Some(-7));
    assert!((25..=40).contains(&paths[0].age), "{}", paths[0].age);
    assert_eq!(prop.feed_status().state, "connected");
    assert_eq!(prop.feed_status().per_minute, 1);

    // Switched off: the connection closes.
    prop.put_settings(PropSettings {
        global: false,
        global_bands: vec!["20m".into()],
    })
    .await
    .unwrap();
    assert_eq!(broker.next().await, Seen::Closed);
}
