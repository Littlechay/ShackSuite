//! Sun indices from a stand-in for NOAA SWPC. In a file of its own because it sets
//! `SHACK_SWPC_URL`, which every server in the process would see.

use axum::{Router, routing::get};
use shack_server::{AppState, db};

async fn fake_swpc() -> String {
    let app = Router::new()
        .route(
            "/json/f107_cm_flux.json",
            get(|| async {
                r#"[{"time_tag":"2026-12-04T20:00:00","frequency":2800,"flux":127.0},
                    {"time_tag":"2026-12-03T20:00:00","frequency":2800,"flux":118.0}]"#
            }),
        )
        .route(
            "/json/solar-cycle/swpc_observed_ssn.json",
            get(|| async { r#"[{"Obsdate":"2026-12-04T00:00:00","swpc_ssn":96}]"# }),
        )
        .route(
            "/products/noaa-planetary-k-index.json",
            get(|| async {
                r#"[{"time_tag":"2026-12-04T21:00:00","Kp":3.33,"a_running":18,"station_count":8},
                    {"time_tag":"2026-12-04T18:00:00","Kp":2.0,"a_running":7,"station_count":8}]"#
            }),
        );
    // No X-ray file: that index stays empty and the error says why.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

#[tokio::test]
async fn indices_are_fetched_and_kept() {
    let url = fake_swpc().await;
    // SAFETY: the only test in this process, and set before any server starts.
    unsafe { std::env::set_var("SHACK_SWPC_URL", &url) };
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    let state = AppState::new(pool);
    let mut events = state.events.subscribe();

    // Nothing is fetched until asked for.
    assert_eq!(state.solar.latest().sfi, None);
    let got = state.solar.refresh().await;
    assert_eq!(got.sfi, Some(127.0));
    assert_eq!(got.ssn, Some(96));
    assert_eq!(got.k, Some(3.33));
    assert_eq!(got.a, Some(13));
    assert_eq!(got.xray, None);
    assert!(
        got.error.as_deref().unwrap_or("").contains("xrays"),
        "{:?}",
        got.error
    );
    assert!(got.fetched_at.is_some());
    assert_eq!(state.solar.latest().sfi, Some(127.0));
    let pushed = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            if let Ok(shack_server::events::ServerEvent::Solar(s)) = events.recv().await {
                return s;
            }
        }
    })
    .await
    .expect("a solar event");
    assert_eq!(pushed.ssn, Some(96));
}
