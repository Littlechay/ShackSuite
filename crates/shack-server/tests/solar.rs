//! Sun indices and the aurora forecast from a stand-in for NOAA SWPC. In a file of its own
//! because it sets `SHACK_SWPC_URL`, which every server in the process would see; the tests
//! run one after the other for the same reason.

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
            "/json/ovation_aurora_latest.json",
            get(|| async {
                r#"{"Observation Time": "2026-12-04T19:42:00Z", "Forecast Time": "2026-12-04T20:31:00Z",
                    "Data Format": "[Longitude, Latitude, Aurora]",
                    "coordinates": [[0, 64, 1], [10, 66, 40], [200, 67, 85], [180, -70, 25]]}"#
            }),
        )
        .route(
            "/json/solar-cycle/predicted-solar-cycle.json",
            get(|| async {
                r#"[{"time-tag":"2026-11","predicted_ssn":81.5},{"time-tag":"2026-12","predicted_ssn":80.9}]"#
            }),
        )
        .route(
            "/text/drap_global_frequencies.txt",
            get(|| async {
                "# Product Valid At : 2026-12-07 01:23 UTC\n\
                 #  X-RAY Message : Normal X-ray Background\n\
                 \x20   -178 -174\n\
                 \x20   ----------\n\
                 \x20 1 |  2.0  4.5\n\
                 \x20-1 |  0.0  0.2\n"
            }),
        )
        .route(
            "/api/stations.json",
            get(|| async {
                // A reading from just now, made up at request time.
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs() as i64;
                let time = shackcore::pskreporter::iso_utc(now - 300);
                format!(
                    r#"[{{"station": {{"name": "Wellington", "code": "WP937", "latitude": "-41.1",
                         "longitude": "174.9"}}, "time": "{}", "fof2": 9.5, "mufd": 30.0, "cs": 90}}]"#,
                    time.trim_end_matches('Z')
                )
            }),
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
async fn indices_and_aurora_are_fetched_and_kept() {
    let url = fake_swpc().await;
    // SAFETY: the only test in this process, and set before any server starts.
    unsafe {
        std::env::set_var("SHACK_SWPC_URL", &url);
        std::env::set_var("SHACK_IONOSONDE_URL", &url);
    };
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
    assert_eq!(got.smoothed_ssn.len(), 2);
    assert_eq!(got.r12_for("2026-12"), 80.9);

    // The aurora forecast: nothing until asked for, then the cells worth drawing.
    assert!(state.aurora.latest().cells.is_empty());
    let aurora = state.aurora.refresh().await;
    assert_eq!(aurora.error, None);
    assert_eq!(
        aurora.cells,
        vec![[-180, -70, 25], [10, 66, 40], [-160, 67, 85]]
    );
    assert_eq!((aurora.north_max, aurora.south_max), (85, 25));
    assert_eq!(aurora.forecast.as_deref(), Some("2026-12-04T20:31:00Z"));
    assert!(aurora.fetched_at.is_some());
    let pushed = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            if let Ok(shack_server::events::ServerEvent::Aurora(a)) = events.recv().await {
                return a;
            }
        }
    })
    .await
    .expect("an aurora event");
    assert_eq!(pushed.cells.len(), 3);
    // Fetched again with nothing new, it isn't pushed again.
    state.aurora.refresh().await;
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(300), async {
            loop {
                if let Ok(shack_server::events::ServerEvent::Aurora(_)) = events.recv().await {
                    return;
                }
            }
        })
        .await
        .is_err()
    );

    // The absorption map.
    let drap = state.drap.refresh().await;
    assert_eq!(drap.error, None);
    assert_eq!(drap.max, 4.5);
    assert_eq!(drap.grid.as_ref().unwrap().values, vec![0.0, 0.2, 2.0, 4.5]);
    assert!(drap.fetched_at.is_some());

    // Ionosonde readings, and the forecasts they correct.
    let iono = state.ionosondes.refresh().await;
    assert_eq!(iono.error, None);
    assert_eq!(iono.stations.len(), 1);
    assert_eq!(iono.stations[0].code, "WP937");
    let muf = state.forecast.muf(0).await;
    assert_eq!(muf.grid.values.len(), 8100);
    assert_eq!(muf.corrected_by, 1);
    assert!(muf.r12 > 0.0);
    let pushed = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            if let Ok(shack_server::events::ServerEvent::Muf(m)) = events.recv().await {
                return m;
            }
        }
    })
    .await
    .expect("a muf event");
    assert_eq!(pushed.grid.values.len(), 8100);

    use shackcore::ionosphere::predict::{LatLon, Mode};
    // No station grid square yet: a path needs a starting place.
    let sydney = LatLon {
        lat: -33.87,
        lon: 151.21,
    };
    assert!(
        state
            .forecast
            .path(None, sydney, Mode::Ssb, None)
            .await
            .is_err()
    );
    let nelson = LatLon {
        lat: -41.27,
        lon: 173.28,
    };
    let path = state
        .forecast
        .path(Some(nelson), sydney, Mode::Ft8, None)
        .await
        .unwrap();
    assert_eq!(path.hours.len(), 24);
    assert!((2000.0..2300.0).contains(&path.distance_km));
    assert_eq!(path.now.bands.len(), 11);
    let cover = state
        .forecast
        .coverage(Some(nelson), "20m", 14.1, Mode::Ft8, 0)
        .await
        .unwrap();
    assert_eq!(cover.grid.values.len(), 8100);
    // Asked again, the same map comes from the cache.
    let again = state
        .forecast
        .coverage(Some(nelson), "20m", 14.1, Mode::Ft8, 0)
        .await
        .unwrap();
    assert!(std::sync::Arc::ptr_eq(&cover, &again));
}
