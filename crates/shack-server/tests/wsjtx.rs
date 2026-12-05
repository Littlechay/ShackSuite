//! The WSJT-X listener, driven with real UDP datagrams.

use std::time::Duration;

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use shack_server::events::ServerEvent;
use shack_server::{AppState, db, store};
use shackcore::wsjtx::{ListenerState, WsjtxSettings};
use tokio::net::UdpSocket;
use tokio::sync::broadcast::Receiver;
use tokio::time::timeout;
use tower::ServiceExt;

const WAIT: Duration = Duration::from_secs(5);
const MAGIC: u32 = 0xADBC_CBDA;

/// Builds datagrams the way Qt's `QDataStream` does.
struct W(Vec<u8>);

impl W {
    fn new(kind: u32) -> Self {
        let mut w = W(Vec::new());
        w.u32(MAGIC).u32(3).u32(kind).s("WSJT-X");
        w
    }
    fn u8(&mut self, v: u8) -> &mut Self {
        self.0.push(v);
        self
    }
    fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend(v.to_be_bytes());
        self
    }
    fn u64(&mut self, v: u64) -> &mut Self {
        self.0.extend(v.to_be_bytes());
        self
    }
    fn s(&mut self, v: &str) -> &mut Self {
        self.u32(v.len() as u32);
        self.0.extend(v.as_bytes());
        self
    }
    /// A UTC `QDateTime` on 2026-12-03.
    fn dt(&mut self, h: u32, m: u32, s: u32) -> &mut Self {
        self.u64(2_440_588 + 20_790)
            .u32((h * 3600 + m * 60 + s) * 1000)
            .u8(1)
    }
}

fn heartbeat() -> Vec<u8> {
    let mut w = W::new(0);
    w.u32(3).s("2.7.0").s("abc");
    w.0
}

fn status(dial: u64, mode: &str, dx: &str) -> Vec<u8> {
    let mut w = W::new(1);
    w.u64(dial).s(mode).s(dx).s("-10").s(mode);
    w.u8(1).u8(0).u8(1).u32(1500).u32(1500);
    w.s("ZL1OSC")
        .s("RF72")
        .s("FN42")
        .u8(0)
        .s("")
        .u8(0)
        .u8(0)
        .u32(20)
        .u32(15);
    w.s("Default").s("");
    w.0
}

fn decode(message: &str) -> Vec<u8> {
    let mut w = W::new(2);
    w.u8(1).u32(45_255_000).u32((-12i32) as u32);
    w.u64(0.3f64.to_bits())
        .u32(1234)
        .s("~")
        .s(message)
        .u8(0)
        .u8(0);
    w.0
}

fn logged(call: &str, mode: &str) -> Vec<u8> {
    let mut w = W::new(5);
    w.dt(12, 36, 45)
        .s(call)
        .s("FN42")
        .u64(14_075_000)
        .s(mode)
        .s("-10")
        .s("-12");
    w.s("5")
        .s("")
        .s("Bob")
        .dt(12, 34, 15)
        .s("")
        .s("ZL1OSC")
        .s("RF72");
    w.0
}

fn logged_adif(call: &str, mode_fields: &str) -> Vec<u8> {
    let mut w = W::new(12);
    let adif = format!(
        "\n<adif_ver:5>3.1.0\n<programid:6>WSJT-X\n<EOH>\n<call:{}>{call} <gridsquare:4>FN42 \
         {mode_fields} <rst_sent:3>-10 <rst_rcvd:3>-12 <qso_date:8>20261203 <time_on:6>123415 \
         <qso_date_off:8>20261203 <time_off:6>123645 <band:3>20m <freq:9>14.075000 \
         <station_callsign:6>ZL1OSC <my_gridsquare:4>RF72 <name:3>Bob <EOR>\n",
        call.len()
    );
    w.s(&adif);
    w.0
}

struct Rig {
    state: AppState,
    events: Receiver<ServerEvent>,
    socket: UdpSocket,
    port: u16,
}

async fn free_port() -> u16 {
    let s = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    s.local_addr().unwrap().port()
}

async fn rig() -> Rig {
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    let state = AppState::new(pool);
    let events = state.events.subscribe();
    let port = free_port().await;
    state
        .wsjtx
        .apply(&WsjtxSettings {
            enabled: true,
            bind_address: "127.0.0.1".into(),
            port,
            // Off here, so only what a test asks for comes back; tested on their own below.
            highlight: vec![],
            send_locator: false,
        })
        .await
        .unwrap();
    for _ in 0..100 {
        let link = state.wsjtx.status();
        if link.listener == ListenerState::Listening
            && link
                .message
                .as_deref()
                .is_some_and(|m| m.ends_with(&port.to_string()))
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    Rig {
        state,
        events,
        socket,
        port,
    }
}

impl Rig {
    async fn send(&self, datagram: Vec<u8>) {
        self.socket
            .send_to(&datagram, ("127.0.0.1", self.port))
            .await
            .unwrap();
    }

    /// The next event matching the filter.
    async fn next<T>(&mut self, mut pick: impl FnMut(ServerEvent) -> Option<T>) -> T {
        timeout(WAIT, async {
            loop {
                if let Some(found) = pick(self.events.recv().await.unwrap()) {
                    return found;
                }
            }
        })
        .await
        .expect("the expected event arrived")
    }

    async fn qsos(&self) -> Vec<shackcore::qso::Qso> {
        store::list_qsos(&self.state.db, &store::QsoFilter::default(), "0", 100, 0)
            .await
            .unwrap()
            .2
    }
}

#[tokio::test]
async fn status_and_heartbeat_show_what_wsjtx_is_doing() {
    let mut rig = rig().await;
    assert!(!rig.state.wsjtx.status().connected);
    rig.send(heartbeat()).await;
    rig.send(status(14_074_000, "FT8", "K1ABC")).await;
    let link = rig
        .next(|e| match e {
            ServerEvent::WsjtxStatus(l) if l.status.is_some() => Some(l),
            _ => None,
        })
        .await;
    assert!(link.connected);
    assert_eq!(link.version.as_deref(), Some("2.7.0"));
    let s = link.status.unwrap();
    assert_eq!(
        (s.dial_freq_hz, s.mode.as_str(), s.dx_call.as_str()),
        (14_074_000, "FT8", "K1ABC")
    );
    assert_eq!(s.de_grid, "RF72");
    assert!(rig.state.wsjtx.status().last_heard.is_some());
}

#[tokio::test]
async fn garbage_is_ignored() {
    let mut rig = rig().await;
    rig.send(b"hello".to_vec()).await;
    rig.send(vec![0xAD, 0xBC, 0xCB, 0xDA, 0, 0]).await;
    rig.send(heartbeat()).await;
    rig.next(|e| matches!(e, ServerEvent::WsjtxStatus(l) if l.connected).then_some(()))
        .await;
}

#[tokio::test]
async fn cq_decodes_carry_their_status_against_the_log() {
    let mut rig = rig().await;
    rig.state
        .dxcc
        .load("England: 14: 27: EU: 52.77: 1.47: 0.0: G:\n G;\nUnited States: 5: 8: NA: 37.5: 91.7: 5.0: K:\n K;\n")
        .await
        .unwrap()
        .unwrap();
    let qso = shackcore::qso::QsoData::from_json(
        json!({"callsign": "G4ABC", "band": "20m", "mode": "FT8",
               "qso_date": "2026-12-01", "time_on": "10:00:00"})
        .to_string()
        .as_bytes(),
    )
    .unwrap();
    let mut conn = rig.state.db.acquire().await.unwrap();
    store::insert_qso(&mut conn, &qso, None, None)
        .await
        .unwrap();
    drop(conn);

    rig.send(status(14_074_000, "FT8", "")).await;
    rig.send(decode("CQ K1ABC FN42")).await;
    let d = rig
        .next(|e| match e {
            ServerEvent::WsjtxDecode(d) => Some(d),
            _ => None,
        })
        .await;
    assert_eq!(d.cq_call.as_deref(), Some("K1ABC"));
    assert_eq!(d.time, "12:34:15");
    assert_eq!(d.status, Some(shackcore::spot::SpotStatus::Atno));
    assert_eq!(d.country.as_deref(), Some("United States"));

    rig.send(decode("CQ DX G3XYZ IO91")).await;
    let d = rig
        .next(|e| match e {
            ServerEvent::WsjtxDecode(d) => Some(d),
            _ => None,
        })
        .await;
    assert_eq!(d.status, Some(shackcore::spot::SpotStatus::NewCall));
    // England is worked but not confirmed; IO91 and the G3 prefix are new.
    let heard = d.heard.as_ref().unwrap();
    assert_eq!(heard.tier, Some(shackcore::awards::Tier::DxccUnconfirmed));
    let needs: Vec<String> = heard.needs.iter().map(|n| n.value.clone()).collect();
    assert!(needs.contains(&"IO91".to_owned()), "{needs:?}");
    assert!(needs.contains(&"G3".to_owned()), "{needs:?}");
    assert!(!needs.contains(&"20m".to_owned()), "{needs:?}");

    // A reply to someone else is shown but not classified.
    rig.send(decode("K1ABC G3XYZ -10")).await;
    let d = rig
        .next(|e| match e {
            ServerEvent::WsjtxDecode(d) => Some(d),
            _ => None,
        })
        .await;
    assert_eq!((d.cq_call, d.status), (None, None));

    // Kept for a client that opens the screen later, newest first; Clear empties them.
    let kept = rig.state.wsjtx.decodes();
    assert_eq!(kept.len(), 3);
    assert_eq!(kept[0].message, "K1ABC G3XYZ -10");
    rig.send(W::new(3).0).await;
    rig.next(|e| matches!(e, ServerEvent::WsjtxClear).then_some(()))
        .await;
    assert!(rig.state.wsjtx.decodes().is_empty());
}

#[tokio::test]
async fn a_logged_qso_is_recorded_once_using_wsjtxs_own_adif() {
    let mut rig = rig().await;
    // WSJT-X sends the QSO message, then the ADIF record.
    rig.send(logged("K1ABC", "FT4")).await;
    rig.send(logged_adif("K1ABC", "<mode:4>MFSK <submode:3>FT4"))
        .await;
    let event = rig
        .next(|e| match e {
            ServerEvent::QsoLogged(q) => Some(q),
            _ => None,
        })
        .await;
    assert!(event.added);
    assert_eq!(event.callsign.as_deref(), Some("K1ABC"));
    assert_eq!(event.band.as_deref(), Some("20m"));

    // Wait past the grace period: the fallback must not add a second copy.
    tokio::time::sleep(Duration::from_millis(2200)).await;
    let qsos = rig.qsos().await;
    assert_eq!(qsos.len(), 1);
    assert_eq!(event.id, Some(qsos[0].id), "the event names the QSO");
    let q = &qsos[0].data;
    assert_eq!(q.callsign.as_deref(), Some("K1ABC"));
    assert_eq!(
        (q.mode.as_deref(), q.submode.as_deref()),
        (Some("MFSK"), Some("FT4"))
    );
    assert_eq!(q.name.as_deref(), Some("Bob"));
    assert_eq!(q.source.as_deref(), Some("wsjtx"));
    assert_eq!(q.time_on.as_deref(), Some("12:34:15"));

    // Sending the same QSO again does not duplicate it.
    rig.send(logged_adif("K1ABC", "<mode:4>MFSK <submode:3>FT4"))
        .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(rig.qsos().await.len(), 1);
}

#[tokio::test]
async fn without_an_adif_record_the_qso_message_is_enough() {
    let mut rig = rig().await;
    rig.send(logged("K1ABC", "FT8")).await;
    let event = rig
        .next(|e| match e {
            ServerEvent::QsoLogged(q) => Some(q),
            _ => None,
        })
        .await;
    assert!(event.added);
    let qsos = rig.qsos().await;
    assert_eq!(qsos.len(), 1);
    let q = &qsos[0].data;
    assert_eq!(
        (q.mode.as_deref(), q.band.as_deref()),
        (Some("FT8"), Some("20m"))
    );
    assert_eq!(q.freq, Some(14.075));
    assert_eq!(q.rst_rcvd.as_deref(), Some("-12"));
    assert_eq!(q.source.as_deref(), Some("wsjtx"));
}

#[tokio::test]
async fn settings_apply_and_report_problems() {
    let rig = rig().await;
    let app = shack_server::app(rig.state.clone());
    let put = |body: Value| {
        let app = app.clone();
        async move {
            let response = app
                .oneshot(
                    Request::builder()
                        .method("PUT")
                        .uri("/api/v1/wsjtx/settings")
                        .header("content-type", "application/json")
                        .body(Body::from(body.to_string()))
                        .unwrap(),
                )
                .await
                .unwrap();
            let status = response.status();
            let bytes = response.into_body().collect().await.unwrap().to_bytes();
            (
                status,
                serde_json::from_slice::<Value>(&bytes).unwrap_or(Value::Null),
            )
        }
    };
    let (status, body) =
        put(json!({"enabled": true, "bind_address": "not an address", "port": 2237})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("bind_address"));
    let (status, _) = put(json!({"enabled": true, "bind_address": "127.0.0.1", "port": 0})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // A port somebody else holds is reported, not fatal.
    let held = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let port = held.local_addr().unwrap().port();
    let (status, _) =
        put(json!({"enabled": true, "bind_address": "127.0.0.1", "port": port})).await;
    assert_eq!(status, StatusCode::OK);
    for _ in 0..100 {
        if rig.state.wsjtx.status().listener == ListenerState::Error {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let link = rig.state.wsjtx.status();
    assert_eq!(link.listener, ListenerState::Error);
    assert!(link.message.unwrap().contains("could not listen"));

    let (status, _) =
        put(json!({"enabled": false, "bind_address": "127.0.0.1", "port": port})).await;
    assert_eq!(status, StatusCode::OK);
    for _ in 0..100 {
        if rig.state.wsjtx.status().listener == ListenerState::Disabled {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(rig.state.wsjtx.status().listener, ListenerState::Disabled);
}

#[tokio::test]
async fn every_station_in_an_exchange_is_heard_and_keeps_its_locator() {
    let mut rig = rig().await;
    rig.state
        .dxcc
        .load("England: 14: 27: EU: 52.77: 1.47: 0.0: G:\n G;\nUnited States: 5: 8: NA: 37.5: 91.7: 5.0: K:\n K,W;\n")
        .await
        .unwrap()
        .unwrap();
    rig.send(status(14_074_000, "FT8", "")).await;

    let mut heard = Vec::new();
    for message in [
        "CQ K1ABC FN42",    // calling, with a locator
        "K1ABC W9XYZ EN37", // answering, with a locator
        "W9XYZ K1ABC -12",  // report: K1ABC's locator is remembered
        "K1ABC W9XYZ R-07", // and W9XYZ's
        "W9XYZ G4ABC RR73", // never gave one: placed by country
        "TNX BOB 73 GL",    // free text: nobody
    ] {
        rig.send(decode(message)).await;
        let d = rig
            .next(|e| match e {
                ServerEvent::WsjtxDecode(d) => Some(d),
                _ => None,
            })
            .await;
        assert_eq!(d.message, message);
        heard.push(d.heard.clone());
    }
    let call_grid_source = |i: usize| {
        let h = heard[i].clone().expect("a station");
        let p = h.position.expect("a position");
        (h.call, h.grid, p.source)
    };
    use shackcore::geo::PositionSource::{Dxcc, Grid};
    assert_eq!(
        call_grid_source(0),
        ("K1ABC".into(), Some("FN42".into()), Grid)
    );
    assert_eq!(
        call_grid_source(1),
        ("W9XYZ".into(), Some("EN37".into()), Grid)
    );
    assert_eq!(
        call_grid_source(2),
        ("K1ABC".into(), Some("FN42".into()), Grid)
    );
    assert_eq!(
        call_grid_source(3),
        ("W9XYZ".into(), Some("EN37".into()), Grid)
    );
    assert_eq!(call_grid_source(4), ("G4ABC".into(), None, Dxcc));
    assert!(heard[5].is_none());
    // Every station heard is judged against the log, not only those calling CQ.
    let g = heard[4].clone().unwrap();
    assert_eq!(g.country.as_deref(), Some("England"));
    assert!(g.status.is_some());
}

/// Posts to the API and returns the status and JSON body.
async fn post(rig: &Rig, uri: &str, body: Value) -> (StatusCode, Value) {
    let response = shack_server::app(rig.state.clone())
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(uri)
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice::<Value>(&bytes).unwrap_or(Value::Null),
    )
}

/// A decode with its time given exactly, as WSJT-X sends it.
fn decode_at(ms: u32, snr: i32, df: u32, mode: &str, message: &str) -> Vec<u8> {
    let mut w = W::new(2);
    w.u8(1).u32(ms).u32(snr as u32);
    w.u64(0.3f64.to_bits())
        .u32(df)
        .s(mode)
        .s(message)
        .u8(0)
        .u8(0);
    w.0
}

/// Waits for a datagram on WSJT-X's own socket.
async fn reply_received(rig: &Rig) -> shackcore::wsjtx::Decode {
    let mut buf = [0u8; 2048];
    let (len, _) = timeout(WAIT, rig.socket.recv_from(&mut buf))
        .await
        .expect("a reply arrived")
        .unwrap();
    let b = &buf[..len];
    // Unpack the Reply the way WSJT-X's MessageClient does.
    let u32_at = |i: usize| u32::from_be_bytes(b[i..i + 4].try_into().unwrap());
    assert_eq!(u32_at(0), 0xADBC_CBDA);
    assert_eq!(u32_at(8), 4, "a Reply message");
    let mut i = 12;
    let string = |i: &mut usize| {
        let len = u32_at(*i) as usize;
        let s = String::from_utf8(b[*i + 4..*i + 4 + len].to_vec()).unwrap();
        *i += 4 + len;
        s
    };
    let id = string(&mut i);
    let time_ms = u32_at(i);
    let snr = u32_at(i + 4) as i32;
    let dt = f64::from_bits(u64::from_be_bytes(b[i + 8..i + 16].try_into().unwrap()));
    let df = u32_at(i + 16);
    i += 20;
    let mode = string(&mut i);
    let message = string(&mut i);
    assert_eq!(&b[i..], [0, 0], "low confidence false, no modifiers");
    shackcore::wsjtx::Decode {
        id,
        time_ms,
        snr,
        dt,
        df,
        mode,
        message,
        ..Default::default()
    }
}

#[tokio::test]
async fn a_decoded_station_can_be_called_from_the_logbook() {
    let mut rig = rig().await;

    // Nothing heard from WSJT-X yet.
    let (code, body) = post(&rig, "/api/v1/wsjtx/call", json!({"call": "K1ABC"})).await;
    assert_eq!(code, StatusCode::CONFLICT, "{body}");

    rig.send(heartbeat()).await;
    rig.send(status(14_074_000, "FT4", "")).await;
    // K1ABC calls CQ at 12:34:52.5 (FT4 periods fall on half seconds), then answers W9XYZ.
    rig.send(decode_at(45_292_500, -9, 1500, "+", "CQ K1ABC FN42"))
        .await;
    rig.send(decode_at(45_300_000, -11, 1510, "+", "W9XYZ K1ABC -12"))
        .await;
    rig.send(decode_at(45_300_000, -15, 900, "+", "K1ABC W9XYZ R-07"))
        .await;
    for _ in 0..3 {
        rig.next(|e| matches!(e, ServerEvent::WsjtxDecode(_)).then_some(()))
            .await;
    }

    // A recent CQ is answered rather than the station's latest message.
    let (code, body) = post(&rig, "/api/v1/wsjtx/call", json!({"call": "k1abc"})).await;
    assert_eq!(code, StatusCode::OK, "{body}");
    assert_eq!(
        body,
        json!({"message": "CQ K1ABC FN42", "calling": true, "program": "WSJT-X"})
    );
    let r = reply_received(&rig).await;
    assert_eq!(
        (
            r.id.as_str(),
            r.time_ms,
            r.snr,
            r.df,
            r.mode.as_str(),
            r.message.as_str()
        ),
        ("WSJT-X", 45_292_500, -9, 1500, "+", "CQ K1ABC FN42")
    );
    assert!((r.dt - 0.3).abs() < 1e-12);

    // A station that never called CQ: its latest message, which WSJT-X only sets up.
    let (code, body) = post(&rig, "/api/v1/wsjtx/call", json!({"call": "W9XYZ"})).await;
    assert_eq!(code, StatusCode::OK, "{body}");
    assert_eq!(body["calling"], false);
    assert_eq!(body["message"], "K1ABC W9XYZ R-07");
    assert_eq!(reply_received(&rig).await.message, "K1ABC W9XYZ R-07");

    // Not heard, and not a callsign.
    let (code, _) = post(&rig, "/api/v1/wsjtx/call", json!({"call": "G4ABC"})).await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    let (code, _) = post(&rig, "/api/v1/wsjtx/call", json!({"call": "G4 ABC"})).await;
    assert_eq!(code, StatusCode::BAD_REQUEST);

    // Once WSJT-X clears its Band Activity window, its old decodes can't be answered.
    let mut w = W::new(3);
    w.u8(0);
    rig.send(w.0).await;
    rig.next(|e| matches!(e, ServerEvent::WsjtxClear).then_some(()))
        .await;
    let (code, _) = post(&rig, "/api/v1/wsjtx/call", json!({"call": "K1ABC"})).await;
    assert_eq!(code, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn transmitting_can_be_stopped_from_the_logbook() {
    let rig = rig().await;
    let (code, _) = post(&rig, "/api/v1/wsjtx/halt", json!({})).await;
    assert_eq!(code, StatusCode::CONFLICT);
    rig.send(heartbeat()).await;
    rig.send(status(14_074_000, "FT8", "K1ABC")).await;
    tokio::time::sleep(Duration::from_millis(200)).await;

    let received = || async {
        let mut buf = [0u8; 256];
        let (len, _) = timeout(WAIT, rig.socket.recv_from(&mut buf))
            .await
            .expect("a message arrived")
            .unwrap();
        buf[..len].to_vec()
    };
    // Stop at once: Halt Tx with "auto Tx only" false.
    let (code, body) = post(&rig, "/api/v1/wsjtx/halt", json!({})).await;
    assert_eq!(code, StatusCode::NO_CONTENT, "{body}");
    let m = received().await;
    assert_eq!(
        u32::from_be_bytes(m[8..12].try_into().unwrap()),
        8,
        "Halt Tx"
    );
    assert_eq!(*m.last().unwrap(), 0);
    // After this transmission: only Enable Tx goes off.
    let (code, _) = post(&rig, "/api/v1/wsjtx/halt", json!({"after_this_one": true})).await;
    assert_eq!(code, StatusCode::NO_CONTENT);
    assert_eq!(*received().await.last().unwrap(), 1);
    let (code, _) = post(&rig, "/api/v1/wsjtx/halt", json!({"now": true})).await;
    assert_eq!(code, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn decodes_addressed_to_this_station_are_marked() {
    let mut rig = rig().await;
    // Before WSJT-X says which callsign it uses, the station callsign in Settings counts.
    sqlx::query("INSERT OR REPLACE INTO station_settings (id, callsign) VALUES (1, 'ZL1OSC')")
        .execute(&rig.state.db)
        .await
        .unwrap();
    let mut check = Vec::new();
    for message in ["ZL1OSC K1ABC FN42", "CQ K1ABC FN42"] {
        rig.send(decode(message)).await;
        let d = rig
            .next(|e| match e {
                ServerEvent::WsjtxDecode(d) if d.message == message => Some(d),
                _ => None,
            })
            .await;
        check.push((message, d.to_me));
    }
    // WSJT-X's "My Call" (ZL1OSC in this status) is what counts once it is known.
    rig.send(status(14_074_000, "FT8", "")).await;
    rig.next(|e| matches!(e, ServerEvent::WsjtxStatus(l) if l.status.is_some()).then_some(()))
        .await;
    for message in [
        "ZL1OSC W9XYZ -12",
        "<ZL1OSC> W9XYZ RR73",
        "K1ABC ZL1OSC R-10",
        "W9XYZ K1ABC -03",
        "TNX ZL1OSC 73 GL",
    ] {
        rig.send(decode(message)).await;
        let d = rig
            .next(|e| match e {
                ServerEvent::WsjtxDecode(d) if d.message == message => Some(d),
                _ => None,
            })
            .await;
        check.push((message, d.to_me));
    }
    assert_eq!(
        check,
        [
            ("ZL1OSC K1ABC FN42", true),
            ("CQ K1ABC FN42", false),
            ("ZL1OSC W9XYZ -12", true),
            ("<ZL1OSC> W9XYZ RR73", true),
            ("K1ABC ZL1OSC R-10", false),
            ("W9XYZ K1ABC -03", false),
            ("TNX ZL1OSC 73 GL", false),
        ]
    );
}

/// The kind of a datagram sent to WSJT-X, and the datagram.
async fn sent_to_wsjtx(rig: &Rig) -> (u32, Vec<u8>) {
    let mut buf = [0u8; 512];
    let (len, _) = timeout(WAIT, rig.socket.recv_from(&mut buf))
        .await
        .expect("a message arrived")
        .unwrap();
    (
        u32::from_be_bytes(buf[8..12].try_into().unwrap()),
        buf[..len].to_vec(),
    )
}

/// Whether a datagram carries this text as a Qt string.
fn carries(datagram: &[u8], text: &str) -> bool {
    let mut field = (text.len() as u32).to_be_bytes().to_vec();
    field.extend(text.as_bytes());
    datagram.windows(field.len()).any(|w| w == field.as_slice())
}

#[tokio::test]
async fn setting_up_a_station_is_sent_to_wsjtx() {
    let rig = rig().await;
    rig.send(heartbeat()).await;
    rig.send(status(14_074_000, "FT8", "")).await;
    tokio::time::sleep(Duration::from_millis(200)).await;

    let (code, body) = post(
        &rig,
        "/api/v1/wsjtx/configure",
        json!({"mode": "ft8", "dx_call": "k1abc", "dx_grid": "fn42"}),
    )
    .await;
    assert_eq!(code, StatusCode::NO_CONTENT, "{body}");
    let (kind, m) = sent_to_wsjtx(&rig).await;
    assert_eq!(kind, 15, "Configure");
    assert!(carries(&m, "FT8") && carries(&m, "K1ABC") && carries(&m, "FN42"));
    assert_eq!(*m.last().unwrap(), 1, "messages made up");
    let (code, _) = post(
        &rig,
        "/api/v1/wsjtx/configure",
        json!({"dx_grid": "nowhere"}),
    )
    .await;
    assert_eq!(code, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn needed_stations_are_coloured_and_the_locator_kept_in_step() {
    let rig = rig().await;
    // The station is portable in RE78 (WSJT-X says RF72).
    store::put_station(
        &rig.state.db,
        &serde_json::from_value(json!({"callsign": "ZL1OSC", "grid_square": "RE78ir"})).unwrap(),
    )
    .await
    .unwrap();
    rig.state
        .dxcc
        .load("United States: 5: 8: NA: 37.5: 91.7: 5.0: K:\n K;\n")
        .await
        .unwrap()
        .unwrap();
    let mut settings = shack_server::wsjtx::get_settings(&rig.state.db)
        .await
        .unwrap();
    settings.highlight = vec!["dxcc".into(), "watch".into()];
    settings.send_locator = true;
    rig.state.wsjtx.apply(&settings).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;

    rig.send(heartbeat()).await;
    rig.send(status(14_074_000, "FT8", "")).await;
    let (kind, m) = sent_to_wsjtx(&rig).await;
    assert_eq!(kind, 11, "Location");
    assert!(carries(&m, "RE78ir"));

    // A station never worked: a new country, coloured.
    rig.send(decode("CQ K1ABC FN42")).await;
    let (kind, m) = sent_to_wsjtx(&rig).await;
    assert_eq!(kind, 13, "Highlight Callsign");
    assert!(carries(&m, "K1ABC"));
    let after_call = m
        .windows(9)
        .position(|w| w == [0, 0, 0, 5, b'K', b'1', b'A', b'B', b'C'])
        .unwrap()
        + 9;
    assert_eq!(m[after_call], 1, "an RGB colour");

    // Switched off: the colour comes off.
    settings.highlight = vec![];
    rig.state.wsjtx.apply(&settings).await.unwrap();
    let (kind, m) = sent_to_wsjtx(&rig).await;
    assert_eq!(kind, 13);
    assert_eq!(m[after_call], 0, "no colour");
}
