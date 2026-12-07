//! The cluster connection manager, against a fake cluster node on a local socket.

use std::time::Duration;

use shack_server::cluster::{ClusterHandle, Target, Timing};
use shack_server::db;
use shack_server::dxcc::Dxcc;
use shack_server::events::{EventBus, ServerEvent};
use shackcore::cluster::{ClusterState, ClusterStatus};
use sqlx::SqlitePool;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::broadcast::Receiver;

const WAIT: Duration = Duration::from_secs(20);

fn fast() -> Timing {
    Timing {
        // Matches the production default. Windows takes about 2 s to report a
        // refused connection to localhost (it retries the SYN), so a shorter
        // timeout races it and the error reads "timed out" instead of "refused".
        connect_timeout: Duration::from_secs(10),
        login_fallback: Duration::from_millis(150),
        command_start_delay: Duration::from_millis(30),
        command_gap: Duration::from_millis(30),
        keepalive: Duration::from_secs(300),
        first_retry: Duration::from_millis(100),
        max_retry: Duration::from_millis(400),
    }
}

async fn setup() -> (SqlitePool, EventBus, ClusterHandle) {
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    let bus = EventBus::new();
    let handle =
        ClusterHandle::start_with(pool.clone(), bus.clone(), Dxcc::new(pool.clone()), fast());
    (pool, bus, handle)
}

fn target(port: u16, commands: &[&str]) -> Target {
    Target {
        host: "127.0.0.1".into(),
        port,
        callsign: "ZL1OSC".into(),
        login_commands: commands.iter().map(|c| (*c).to_owned()).collect(),
        retention_hours: 24,
    }
}

async fn listen() -> (TcpListener, u16) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    (listener, port)
}

/// Waits for an event the test is interested in.
async fn wait_for<T>(
    rx: &mut Receiver<ServerEvent>,
    mut pick: impl FnMut(&ServerEvent) -> Option<T>,
) -> T {
    tokio::time::timeout(WAIT, async {
        loop {
            let event = rx.recv().await.expect("the event bus stayed open");
            if let Some(found) = pick(&event) {
                return found;
            }
        }
    })
    .await
    .expect("timed out waiting for an event")
}

fn state_is(state: ClusterState) -> impl FnMut(&ServerEvent) -> Option<ClusterStatus> {
    move |e| match e {
        ServerEvent::ClusterStatus(s) if s.state == state => Some(s.clone()),
        _ => None,
    }
}

async fn read_line(reader: &mut BufReader<tokio::net::tcp::OwnedReadHalf>) -> Vec<u8> {
    let mut line = Vec::new();
    tokio::time::timeout(WAIT, reader.read_until(b'\n', &mut line))
        .await
        .expect("the node was sent a line")
        .unwrap();
    line
}

#[tokio::test]
async fn logs_in_negotiates_stores_spots_and_carries_commands() {
    let (pool, bus, handle) = setup().await;
    let mut rx = bus.subscribe();
    let (listener, port) = listen().await;

    let node = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let (r, mut w) = stream.into_split();
        let mut r = BufReader::new(r);
        // Telnet option negotiation, a banner, and a prompt with no newline.
        w.write_all(&[255, 253, 1, 255, 251, 3]).await.unwrap();
        w.write_all(b"Welcome to TestNode\r\nlogin: ")
            .await
            .unwrap();
        let login = read_line(&mut r).await;
        assert_eq!(&login[..3], [255, 252, 1], "refused the echo option");
        assert!(login.ends_with(b"ZL1OSC\r\n"), "{login:?}");
        w.write_all(b"Hello Chris\r\n").await.unwrap();
        w.write_all(
            b"DX de K1ABC:     14074.0  VP8LP        CQ FT8                       0123Z\r\n",
        )
        .await
        .unwrap();
        // The same spot again, a non-spot, and a propagation bulletin.
        w.write_all(
            b"DX de K1ABC:     14074.0  VP8LP        CQ FT8                       0123Z\r\n",
        )
        .await
        .unwrap();
        w.write_all(b"WWV de VE7CC <19>:   SFI=150, A=7, K=2\r\n")
            .await
            .unwrap();
        let command = read_line(&mut r).await;
        assert_eq!(command, b"sh/dx 5\r\n");
        w.write_all(b"1 spot shown\r\n").await.unwrap();
        let bye = read_line(&mut r).await;
        assert_eq!(bye, b"bye\r\n");
    });

    handle.connect(target(port, &[])).await;
    let status = wait_for(&mut rx, state_is(ClusterState::Connected)).await;
    assert_eq!(status.callsign.as_deref(), Some("ZL1OSC"));

    let spot = wait_for(&mut rx, |e| match e {
        ServerEvent::Spot(s) => Some(s.clone()),
        _ => None,
    })
    .await;
    assert_eq!(spot.dx_call, "VP8LP");
    assert_eq!(spot.band.as_deref(), Some("20m"));
    assert_eq!(spot.mode.as_deref(), Some("FT8"));
    assert_eq!(spot.spotter.as_deref(), Some("K1ABC"));

    handle.send("sh/dx 5".into()).await.unwrap();
    let reply = wait_for(&mut rx, |e| match e {
        ServerEvent::ClusterLine(l) if l.text == "1 spot shown" => Some(()),
        _ => None,
    })
    .await;
    let () = reply;

    handle.disconnect().await;
    wait_for(&mut rx, state_is(ClusterState::Disconnected)).await;
    tokio::time::timeout(WAIT, node).await.unwrap().unwrap();

    let stored: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM spots")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored, 1, "the repeat was not stored twice");
}

#[tokio::test]
async fn spots_listed_for_sh_dx_are_stored_with_their_dates() {
    let (pool, bus, handle) = setup().await;
    let mut rx = bus.subscribe();
    let (listener, port) = listen().await;

    let node = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let (r, mut w) = stream.into_split();
        let mut r = BufReader::new(r);
        w.write_all(b"login: ").await.unwrap();
        read_line(&mut r).await;
        let command = read_line(&mut r).await;
        assert_eq!(command, b"sh/dx\r\n");
        // As DX Spider answers, newest first, then its prompt.
        w.write_all(
            b"  14074.0 F4HSR        6-Dec-2026 2121Z FT8 JN09>JN16             <F4DJG>\r\n\
               7001.0 K2NG         6-Dec-2026 2120Z CQ ASIA LP                <4X1GA>\r\n\
              ZL1OSC de 9M2PJU-2  6-Dec-2026 2122Z dxspider >\r\n",
        )
        .await
        .unwrap();
        let bye = read_line(&mut r).await;
        assert_eq!(bye, b"bye\r\n");
    });

    handle.connect(target(port, &[])).await;
    wait_for(&mut rx, state_is(ClusterState::Connected)).await;
    handle.send("sh/dx".into()).await.unwrap();

    let first = wait_for(&mut rx, |e| match e {
        ServerEvent::Spot(s) => Some(s.clone()),
        _ => None,
    })
    .await;
    assert_eq!(first.dx_call, "F4HSR");
    assert_eq!(first.spotter.as_deref(), Some("F4DJG"));
    assert_eq!(first.spot_time, "2026-12-06T21:21:00Z");
    assert_eq!(first.mode.as_deref(), Some("FT8"));
    let second = wait_for(&mut rx, |e| match e {
        ServerEvent::Spot(s) => Some(s.clone()),
        _ => None,
    })
    .await;
    assert_eq!(second.dx_call, "K2NG");
    assert_eq!(second.band.as_deref(), Some("40m"));

    handle.disconnect().await;
    wait_for(&mut rx, state_is(ClusterState::Disconnected)).await;
    tokio::time::timeout(WAIT, node).await.unwrap().unwrap();

    let stored: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM spots")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored, 2, "the node's prompt is not a spot");
}

#[tokio::test]
async fn logs_in_anyway_when_there_is_no_prompt_and_sends_login_commands() {
    let (_, bus, handle) = setup().await;
    let mut rx = bus.subscribe();
    let (listener, port) = listen().await;

    let node = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let (r, _w) = stream.into_split();
        let mut r = BufReader::new(r);
        // Silent node: it says nothing until it hears from the client.
        assert_eq!(read_line(&mut r).await, b"ZL1OSC\r\n");
        assert_eq!(read_line(&mut r).await, b"set/name Chris\r\n");
        assert_eq!(read_line(&mut r).await, b"set/qth Nelson\r\n");
    });

    handle
        .connect(target(port, &["set/name Chris", "set/qth Nelson"]))
        .await;
    wait_for(&mut rx, state_is(ClusterState::Connected)).await;
    tokio::time::timeout(WAIT, node).await.unwrap().unwrap();
    handle.disconnect().await;
}

#[tokio::test]
async fn reconnects_when_the_node_drops_the_connection() {
    let (_, bus, handle) = setup().await;
    let mut rx = bus.subscribe();
    let (listener, port) = listen().await;

    let node = tokio::spawn(async move {
        // First connection: log in, then hang up.
        let (stream, _) = listener.accept().await.unwrap();
        let (r, mut w) = stream.into_split();
        let mut r = BufReader::new(r);
        w.write_all(b"login: ").await.unwrap();
        read_line(&mut r).await;
        drop((r, w));
        // Second connection: stay up.
        let (stream, _) = listener.accept().await.unwrap();
        let (mut r, mut w) = stream.into_split();
        w.write_all(b"login: ").await.unwrap();
        let mut buf = [0u8; 64];
        let _ = r.read(&mut buf).await.unwrap();
        // Hold the connection open until the client says bye.
        let _ = r.read(&mut buf).await;
    });

    handle.connect(target(port, &[])).await;
    wait_for(&mut rx, state_is(ClusterState::Connected)).await;
    let waiting = wait_for(&mut rx, state_is(ClusterState::Reconnecting)).await;
    assert!(waiting.message.unwrap().contains("closed"));
    wait_for(&mut rx, state_is(ClusterState::Connected)).await;

    handle.disconnect().await;
    wait_for(&mut rx, state_is(ClusterState::Disconnected)).await;
    tokio::time::timeout(WAIT, node).await.unwrap().unwrap();
}

#[tokio::test]
async fn a_refused_connection_is_reported_and_retried_until_disconnected() {
    let (_, bus, handle) = setup().await;
    let mut rx = bus.subscribe();
    // A port nothing is listening on.
    let (listener, port) = listen().await;
    drop(listener);

    handle.connect(target(port, &[])).await;
    let first = wait_for(&mut rx, state_is(ClusterState::Reconnecting)).await;
    assert!(first.message.unwrap().contains("refused"));
    // It keeps trying, and stays "reconnecting" between attempts.
    let again = wait_for(&mut rx, state_is(ClusterState::Reconnecting)).await;
    assert!(again.message.unwrap().contains("refused"));

    handle.disconnect().await;
    wait_for(&mut rx, state_is(ClusterState::Disconnected)).await;
    assert_eq!(handle.status().state, ClusterState::Disconnected);
}

#[tokio::test]
async fn connecting_to_another_node_switches_over() {
    let (_, bus, handle) = setup().await;
    let mut rx = bus.subscribe();
    let (first, first_port) = listen().await;
    let (second, second_port) = listen().await;

    let first_node = tokio::spawn(async move {
        let (stream, _) = first.accept().await.unwrap();
        let (mut r, mut w) = stream.into_split();
        w.write_all(b"login: ").await.unwrap();
        let mut seen = Vec::new();
        r.read_to_end(&mut seen).await.unwrap();
        String::from_utf8_lossy(&seen).into_owned()
    });
    let second_node = tokio::spawn(async move {
        let (stream, _) = second.accept().await.unwrap();
        let (_r, mut w) = stream.into_split();
        w.write_all(b"login: ").await.unwrap();
        tokio::time::sleep(Duration::from_millis(500)).await;
    });

    handle.connect(target(first_port, &[])).await;
    wait_for(&mut rx, state_is(ClusterState::Connected)).await;
    handle.connect(target(second_port, &[])).await;
    let status = wait_for(&mut rx, |e| match e {
        ServerEvent::ClusterStatus(s)
            if s.state == ClusterState::Connected && s.port == Some(second_port) =>
        {
            Some(s.clone())
        }
        _ => None,
    })
    .await;
    assert_eq!(status.port, Some(second_port));

    let said = tokio::time::timeout(WAIT, first_node)
        .await
        .unwrap()
        .unwrap();
    assert!(
        said.contains("ZL1OSC") && said.ends_with("bye\r\n"),
        "{said:?}"
    );
    second_node.await.unwrap();
    handle.disconnect().await;
}

#[tokio::test]
async fn auto_connect_starts_with_the_server() {
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    let (listener, port) = listen().await;
    sqlx::query(
        "UPDATE cluster_settings SET host = '127.0.0.1', port = ?, login_callsign = 'ZL1OSC', \
         auto_connect = 1 WHERE id = 1",
    )
    .bind(i64::from(port))
    .execute(&pool)
    .await
    .unwrap();

    let bus = EventBus::new();
    let mut rx = bus.subscribe();
    let handle = ClusterHandle::start_with(pool.clone(), bus, Dxcc::new(pool), fast());
    let (stream, _) = tokio::time::timeout(WAIT, listener.accept())
        .await
        .expect("the server connected by itself")
        .unwrap();
    let mut stream = stream;
    stream.write_all(b"login: ").await.unwrap();
    wait_for(&mut rx, state_is(ClusterState::Connected)).await;
    let mut buf = [0u8; 16];
    let n = TcpStream::read(&mut stream, &mut buf).await.unwrap();
    assert_eq!(&buf[..n], b"ZL1OSC\r\n");
    handle.disconnect().await;
}
