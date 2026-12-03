use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use shack_server::{AppState, db};
use shackcore::adif::ImportReport;
use tower::ServiceExt;

async fn new_app() -> Router {
    let pool = db::open_in_memory().await.unwrap();
    db::migrate(&pool).await.unwrap();
    shack_server::app(AppState { db: pool })
}

async fn send(
    app: &Router,
    method: &str,
    uri: &str,
    body: impl Into<Body>,
) -> (StatusCode, Vec<u8>) {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(uri)
                .body(body.into())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, bytes.to_vec())
}

async fn send_json(app: &Router, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
    let (status, bytes) = send(app, method, uri, body.to_string()).await;
    let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, value)
}

async fn get_json(app: &Router, uri: &str) -> (StatusCode, Value) {
    let (status, bytes) = send(app, "GET", uri, Body::empty()).await;
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

fn valid_qso() -> Value {
    json!({
        "callsign": "g4abc",
        "band": "20M",
        "freq": 14.074,
        "mode": "ft8",
        "qso_date": "2026-01-31",
        "time_on": "12:34",
        "grid": "io91wm"
    })
}

#[tokio::test]
async fn station_settings_start_empty_then_can_be_saved_and_replaced() {
    let app = new_app().await;
    let (status, body) = get_json(&app, "/api/v1/station").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(body["error"].is_string());

    let (status, body) = send_json(
        &app,
        "PUT",
        "/api/v1/station",
        json!({"callsign": "g4abc", "grid_square": "io91wm", "dxcc": 223}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["callsign"], "G4ABC");
    assert_eq!(body["grid_square"], "IO91wm");

    let (status, body) = send_json(
        &app,
        "PUT",
        "/api/v1/station",
        json!({"callsign": "G4XYZ", "qth": "Leeds"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["callsign"], "G4XYZ");
    assert_eq!(
        body["grid_square"],
        Value::Null,
        "PUT replaces the settings"
    );

    let (_, body) = get_json(&app, "/api/v1/station").await;
    assert_eq!(body["qth"], "Leeds");
}

#[tokio::test]
async fn invalid_station_settings_are_rejected() {
    let app = new_app().await;
    for body in [
        json!({"callsign": ""}),
        json!({"callsign": "G4ABC", "grid_square": "zz"}),
        json!({"callsign": "G4ABC", "bogus": 1}),
        json!({"qth": "no callsign"}),
    ] {
        let (status, response) = send_json(&app, "PUT", "/api/v1/station", body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{response}");
        assert!(response["error"].is_string());
    }
}

#[tokio::test]
async fn a_qso_can_be_created_and_fetched() {
    let app = new_app().await;
    let (status, created) = send_json(&app, "POST", "/api/v1/qsos", valid_qso()).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created["id"], 1);
    assert_eq!(created["callsign"], "G4ABC");
    assert_eq!(created["band"], "20m");
    assert_eq!(created["mode"], "FT8");
    assert_eq!(created["time_on"], "12:34:00");
    assert_eq!(created["grid"], "IO91wm");
    assert_eq!(created["freq"], 14.074);
    assert_eq!(created["source"], "manual");
    assert_eq!(created["rst_sent"], Value::Null);
    assert!(created["created_at"].as_str().unwrap().ends_with('Z'));

    let (status, fetched) = get_json(&app, "/api/v1/qsos/1").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched, created);
}

#[tokio::test]
async fn invalid_qsos_are_rejected_with_a_message() {
    let app = new_app().await;
    let cases = [
        ("missing band and freq", {
            let mut q = valid_qso();
            q.as_object_mut().unwrap().remove("band");
            q.as_object_mut().unwrap().remove("freq");
            q
        }),
        ("bad date", {
            let mut q = valid_qso();
            q["qso_date"] = json!("2026-02-30");
            q
        }),
        ("unknown field", {
            let mut q = valid_qso();
            q["bogus"] = json!(1);
            q
        }),
        ("missing callsign", {
            let mut q = valid_qso();
            q.as_object_mut().unwrap().remove("callsign");
            q
        }),
        ("negative frequency", {
            let mut q = valid_qso();
            q["freq"] = json!(-1.0);
            q
        }),
        ("unknown contest", {
            let mut q = valid_qso();
            q["contest_id"] = json!(99);
            q
        }),
    ];
    for (name, body) in cases {
        let (status, response) = send_json(&app, "POST", "/api/v1/qsos", body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{name}: {response}");
        assert!(response["error"].is_string(), "{name}");
    }
    let (status, _) = send(&app, "POST", "/api/v1/qsos", "not json").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (_, list) = get_json(&app, "/api/v1/qsos").await;
    assert_eq!(list["total"], 0, "rejected QSOs must not be stored");
}

#[tokio::test]
async fn unknown_qso_is_not_found() {
    let app = new_app().await;
    let (status, body) = get_json(&app, "/api/v1/qsos/42").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(body["error"].is_string());
}

#[tokio::test]
async fn qsos_list_newest_first_with_paging() {
    let app = new_app().await;
    for (i, date) in ["2026-01-01", "2026-01-03", "2026-01-02"]
        .iter()
        .enumerate()
    {
        let mut q = valid_qso();
        q["qso_date"] = json!(date);
        q["callsign"] = json!(format!("G4AB{i}"));
        let (status, _) = send_json(&app, "POST", "/api/v1/qsos", q).await;
        assert_eq!(status, StatusCode::CREATED);
    }

    let (status, list) = get_json(&app, "/api/v1/qsos").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list["total"], 3);
    assert_eq!(list["limit"], 100);
    let dates: Vec<&str> = list["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q["qso_date"].as_str().unwrap())
        .collect();
    assert_eq!(dates, ["2026-01-03", "2026-01-02", "2026-01-01"]);

    let (_, page) = get_json(&app, "/api/v1/qsos?limit=1&offset=1").await;
    assert_eq!(page["total"], 3);
    assert_eq!(page["items"].as_array().unwrap().len(), 1);
    assert_eq!(page["items"][0]["qso_date"], "2026-01-02");

    let (_, clamped) = get_json(&app, "/api/v1/qsos?limit=100000&offset=-5").await;
    assert_eq!(clamped["limit"], 1000);
    assert_eq!(clamped["offset"], 0);
}

const SAMPLE_ADIF: &str = "Sample\n<ADIF_VER:5>3.1.4\n<EOH>\n\
<CALL:5>G4ABC<QSO_DATE:8>20260131<TIME_ON:4>1234<BAND:3>20m<MODE:3>FT8<FREQ:6>14.074<GRIDSQUARE:6>IO91wm<EOR>\n\
<CALL:5>DL1XX<QSO_DATE:8>20260201<TIME_ON:6>010203<BAND:3>40m<MODE:2>CW<MY_UNKNOWN:1>x<EOR>\n\
<QSO_DATE:8>20260202<TIME_ON:4>0000<BAND:3>20m<MODE:3>FT8<EOR>\n";

#[tokio::test]
async fn adif_import_reports_what_it_did_and_skips_duplicates() {
    let app = new_app().await;
    let (status, bytes) = send(&app, "POST", "/api/v1/adif/import", SAMPLE_ADIF).await;
    assert_eq!(status, StatusCode::OK);
    let report: ImportReport = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(report.total_records, 3);
    assert_eq!(report.imported, 2);
    assert_eq!(report.invalid, 1);
    assert_eq!(report.skipped_duplicates, 0);
    assert_eq!(report.ignored_fields.get("MY_UNKNOWN"), Some(&1));
    assert!(report.messages.iter().any(|m| m.starts_with("record 3")));

    let (_, list) = get_json(&app, "/api/v1/qsos").await;
    assert_eq!(list["total"], 2);
    assert_eq!(list["items"][0]["source"], "adif_import");
    assert_eq!(list["items"][1]["time_on"], "12:34:00");

    let (_, bytes) = send(&app, "POST", "/api/v1/adif/import", SAMPLE_ADIF).await;
    let again: ImportReport = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(again.imported, 0);
    assert_eq!(again.skipped_duplicates, 2);
    assert_eq!(again.invalid, 1);
}

#[tokio::test]
async fn adif_import_rejects_a_malformed_file_without_importing_anything() {
    let app = new_app().await;
    let (status, bytes) = send(
        &app,
        "POST",
        "/api/v1/adif/import",
        "<CALL:5>G4ABC<EOR><CALL>oops<EOR>",
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert!(body["error"].as_str().unwrap().contains("ADIF"));
    let (_, list) = get_json(&app, "/api/v1/qsos").await;
    assert_eq!(list["total"], 0);
}

#[tokio::test]
async fn adif_export_contains_the_log() {
    let app = new_app().await;
    send_json(&app, "POST", "/api/v1/qsos", valid_qso()).await;

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/adif/export")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let disposition = response.headers()["content-disposition"]
        .to_str()
        .unwrap()
        .to_owned();
    assert!(disposition.contains("shack-suite.adi"));
    let text = String::from_utf8(
        response
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(text.contains("<ADIF_VER:5>3.1.4"));
    assert!(text.contains("<PROGRAMID:10>ShackSuite"));
    assert!(text.contains("<CALL:5>G4ABC"));
    assert!(text.contains("<QSO_DATE:8>20260131"));
    assert!(text.contains("<TIME_ON:6>123400"));
    assert!(text.contains("<EOR>"));
}

#[tokio::test]
async fn export_then_import_into_a_fresh_log_gives_the_same_qsos() {
    let source = new_app().await;
    let mut full = valid_qso();
    full["tx_power"] = json!(50.0);
    full["dxcc"] = json!(223);
    full["lotw_qsl_rcvd"] = json!("y");
    full["lotw_rcvd_date"] = json!("2026-02-02");
    full["name"] = json!("Jürgen");
    send_json(&source, "POST", "/api/v1/qsos", full).await;
    let mut second = valid_qso();
    second["callsign"] = json!("DL1XX");
    second["qso_date"] = json!("2026-01-30");
    send_json(&source, "POST", "/api/v1/qsos", second).await;

    let (status, exported) = send(&source, "GET", "/api/v1/adif/export", Body::empty()).await;
    assert_eq!(status, StatusCode::OK);

    let target = new_app().await;
    let (status, bytes) = send(&target, "POST", "/api/v1/adif/import", exported).await;
    assert_eq!(status, StatusCode::OK);
    let report: ImportReport = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(report.imported, 2, "{report:?}");
    assert_eq!(report.invalid, 0);
    assert!(report.ignored_fields.is_empty());

    // Ids are assigned in import order (oldest first), so compare by callsign.
    let by_call = |list: &Value| -> Vec<Value> {
        let mut items: Vec<Value> = list["items"].as_array().unwrap().clone();
        items.sort_by_key(|q| q["callsign"].as_str().unwrap().to_owned());
        for q in &mut items {
            q.as_object_mut().unwrap().remove("id");
        }
        items
    };
    let (_, a) = get_json(&source, "/api/v1/qsos").await;
    let (_, b) = get_json(&target, "/api/v1/qsos").await;
    assert_eq!(by_call(&a), by_call(&b));
}

#[tokio::test]
async fn openapi_describes_the_new_endpoints() {
    let app = new_app().await;
    let (_, doc) = get_json(&app, "/api/v1/openapi.json").await;
    for (path, method) in [
        ("/api/v1/station", "get"),
        ("/api/v1/station", "put"),
        ("/api/v1/qsos", "get"),
        ("/api/v1/qsos", "post"),
        ("/api/v1/qsos/{id}", "get"),
        ("/api/v1/adif/import", "post"),
        ("/api/v1/adif/export", "get"),
    ] {
        assert!(doc["paths"][path][method].is_object(), "{method} {path}");
    }
    for schema in [
        "Qso",
        "QsoData",
        "QsoList",
        "StationSettings",
        "ImportReport",
        "ErrorResponse",
    ] {
        assert!(doc["components"]["schemas"][schema].is_object(), "{schema}");
    }
}
