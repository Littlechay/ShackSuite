use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use shack_server::{AppState, db};
use shackcore::HealthResponse;
use tower::ServiceExt;

async fn get(uri: &str) -> (StatusCode, Vec<u8>) {
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    let response = shack_server::app(AppState::new(pool))
        .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, body.to_vec())
}

#[tokio::test]
async fn health_endpoint_reports_ok() {
    let (status, body) = get("/api/v1/health").await;
    assert_eq!(status, StatusCode::OK);

    let health: HealthResponse = serde_json::from_slice(&body).unwrap();
    assert_eq!(health.status, "ok");
    assert_eq!(health.api_version, "v1");
}

#[tokio::test]
async fn openapi_document_describes_the_health_endpoint() {
    let (status, body) = get("/api/v1/openapi.json").await;
    assert_eq!(status, StatusCode::OK);

    let document: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(document["info"]["title"], "Shack Suite API");
    assert!(document["paths"]["/api/v1/health"]["get"].is_object());
    assert!(document["components"]["schemas"]["HealthResponse"].is_object());
}

#[tokio::test]
async fn unknown_paths_return_not_found() {
    let (status, _) = get("/api/v1/nonexistent").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn forecasts_say_what_is_wrong_with_a_request() {
    // No grid square set, and no starting place given.
    let (status, body) = get("/api/v1/forecast/path?lat=51.5&lon=-0.1").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(String::from_utf8_lossy(&body).contains("grid square"));
    let (status, _) = get("/api/v1/forecast/path?lat=95&lon=0&from_lat=0&from_lon=0").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = get("/api/v1/forecast/path?lat=10&lon=0&from_lat=0&from_lon=0&mode=am").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) =
        get("/api/v1/forecast/path?lat=10&lon=0&from_lat=0&from_lon=0&date=yesterday").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = get("/api/v1/forecast/coverage?band=11m&from_lat=0&from_lon=0").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, body) = get(
        "/api/v1/forecast/path?lat=51.5&lon=-0.1&from_lat=-41.3&from_lon=173.3&mode=cw&date=2026-12-07",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let forecast: shackcore::ionosphere::predict::PathForecast =
        serde_json::from_slice(&body).unwrap();
    assert_eq!(forecast.hours.len(), 24);
    assert_eq!(forecast.hours[0].time, "2026-12-07T00:00:00Z");
    // Nelson to London on 7 December: the low bands' greyline windows through that day,
    // among them New Zealand's sunset meeting Britain's sunrise on 80 m.
    let windows = &forecast.greyline;
    assert!(!windows.is_empty());
    assert!(windows.iter().all(|w| w.start.starts_with("2026-12-07")
        && w.start <= w.peak
        && w.peak <= w.end
        && w.reliability >= 10
        && w.reliability >= w.reliability_without));
    let mutual = windows
        .iter()
        .find(|w| w.band == "80m" && w.both_ends)
        .unwrap_or_else(|| panic!("{windows:#?}"));
    // In the dark the 80 m path is open anyway; the window adds to it.
    assert!(
        mutual.reliability > mutual.reliability_without,
        "{mutual:#?}"
    );
    assert!(windows.windows(2).all(|p| p[0].start <= p[1].start));
}
