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
    let response = shack_server::app(AppState { db: pool })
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
